//! The refresh token in a file that only the user can open.
//!
//! For a system with no credential store. The file is not encrypted: its
//! protection is the permission bits of the file and of its directory.

use std::{
    fs::{self, DirBuilder, File, Metadata, OpenOptions, Permissions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::PathBuf,
};

use crate::{
    credential_store::{CredentialStore, StoreError},
    secret::Secret,
};

const FILE_NAME: &str = "refresh-token";
/// The XDG Base Directory Specification asks for this mode when a
/// directory is created.
const DIRECTORY_MODE: u32 = 0o700;
const FILE_MODE: u32 = 0o600;
/// The permission bits of the group and of others.
const OTHERS_MASK: u32 = 0o077;
/// Far above the length of a refresh token. The limit bounds what a wrong
/// file can make the client read.
const MAX_TOKEN_BYTES: u64 = 16 * 1024;

/// Stores the refresh token in the file `refresh-token` of one directory.
///
/// The store has no call that returns the user's ID. It relies on the
/// modes instead: a directory with no permission for group and others, and
/// a file with none, can be used only by their owner. So when the store can
/// use them, the user owns them. The store also requires that both have the
/// same owner, which covers a privileged user.
pub struct FileStore {
    directory: PathBuf,
    path: PathBuf,
    temporary: PathBuf,
}

impl FileStore {
    /// `directory` holds the token file. The first save creates it.
    pub fn new(directory: PathBuf) -> Self {
        Self::named(directory, FILE_NAME)
    }

    /// The same for the sign-in `id`, one of several, in a file of its own
    /// (#286). `id` must be fit for the name of a file.
    pub fn new_for(directory: PathBuf, id: &str) -> Self {
        Self::named(directory, &format!("{FILE_NAME}-{id}"))
    }

    pub(crate) fn named(directory: PathBuf, name: &str) -> Self {
        Self {
            path: directory.join(name),
            temporary: directory.join(format!("{name}.tmp")),
            directory,
        }
    }

    /// Returns the owner of the directory, or `None` when it does not
    /// exist. Refuses a directory that other users can use.
    fn checked_directory(&self) -> Result<Option<u32>, StoreError> {
        // Not `metadata`: a symbolic link must not stand in for the directory.
        let metadata = match fs::symlink_metadata(&self.directory) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(failed(error)),
        };
        if !metadata.file_type().is_dir() {
            return Err(insecure("the token directory is not a directory"));
        }
        if metadata.mode() & OTHERS_MASK != 0 {
            return Err(insecure("other users can use the token directory"));
        }
        Ok(Some(metadata.uid()))
    }

    /// Writes `bytes` to the temporary file and renames it over the
    /// token file, so that a reader sees the old token or the new one.
    fn write_and_rename(&self, bytes: &[u8], directory_owner: u32) -> Result<(), StoreError> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(FILE_MODE)
            .open(&self.temporary)
            .map_err(failed)?;
        // The umask of the process can only remove bits from the mode above.
        file.set_permissions(Permissions::from_mode(FILE_MODE))
            .map_err(failed)?;
        check_file(&file.metadata().map_err(failed)?, directory_owner)?;

        file.write_all(bytes).map_err(failed)?;
        file.sync_all().map_err(failed)?;
        drop(file);

        fs::rename(&self.temporary, &self.path).map_err(failed)?;
        // The rename is durable once the directory is synced.
        File::open(&self.directory)
            .and_then(|directory| directory.sync_all())
            .map_err(failed)
    }

    /// Replaces what the file holds.
    pub(crate) fn save_bytes(&self, bytes: &[u8]) -> Result<(), StoreError> {
        DirBuilder::new()
            .recursive(true)
            .mode(DIRECTORY_MODE)
            .create(&self.directory)
            .map_err(failed)?;
        let directory_owner = self
            .checked_directory()?
            .ok_or_else(|| insecure("the token directory is not a directory"))?;

        // A temporary file can be left by a run that was stopped.
        remove_if_present(&self.temporary)?;
        let result = self.write_and_rename(bytes, directory_owner);
        if result.is_err() {
            // The failure of the save is the error to report.
            let _ = fs::remove_file(&self.temporary);
        }
        result
    }

    /// What the file holds; none when there is none.
    pub(crate) fn load_bytes(&self) -> Result<Option<Vec<u8>>, StoreError> {
        let Some(directory_owner) = self.checked_directory()? else {
            return Ok(None);
        };

        // Not `metadata`: a symbolic link must not stand in for the file.
        let link_metadata = match fs::symlink_metadata(&self.path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(failed(error)),
        };
        if !link_metadata.file_type().is_file() {
            return Err(insecure("the token file is not a regular file"));
        }

        let file = File::open(&self.path).map_err(failed)?;
        // The checks run on the opened file, which is the one that is read.
        let metadata = file.metadata().map_err(failed)?;
        if (metadata.dev(), metadata.ino()) != (link_metadata.dev(), link_metadata.ino()) {
            return Err(insecure("the token file changed while it was opened"));
        }
        check_file(&metadata, directory_owner)?;
        if metadata.len() > MAX_TOKEN_BYTES {
            return Err(StoreError::InvalidStoredValue);
        }

        let mut bytes = Vec::new();
        file.take(MAX_TOKEN_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(failed)?;
        if bytes.len() as u64 > MAX_TOKEN_BYTES {
            return Err(StoreError::InvalidStoredValue);
        }
        Ok(Some(bytes))
    }
}

impl CredentialStore for FileStore {
    fn save(&self, refresh_token: &Secret) -> Result<(), StoreError> {
        self.save_bytes(refresh_token.expose().as_bytes())
    }

    fn load(&self) -> Result<Option<Secret>, StoreError> {
        let Some(bytes) = self.load_bytes()? else {
            return Ok(None);
        };
        String::from_utf8(bytes)
            .ok()
            .and_then(|value| Secret::new(value).ok())
            .map(Some)
            .ok_or(StoreError::InvalidStoredValue)
    }

    fn delete(&self) -> Result<(), StoreError> {
        remove_if_present(&self.path)?;
        remove_if_present(&self.temporary)
    }
}

/// Refuses a file that is not a regular file of the directory's owner
/// with no permission for group and others.
fn check_file(metadata: &Metadata, directory_owner: u32) -> Result<(), StoreError> {
    if !metadata.file_type().is_file() {
        return Err(insecure("the token file is not a regular file"));
    }
    if metadata.mode() & OTHERS_MASK != 0 {
        return Err(insecure("other users can read the token file"));
    }
    if metadata.uid() != directory_owner {
        return Err(insecure(
            "the token file and its directory have different owners",
        ));
    }
    Ok(())
}

fn remove_if_present(path: &std::path::Path) -> Result<(), StoreError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(failed(error)),
    }
}

fn insecure(reason: &'static str) -> StoreError {
    StoreError::Insecure { reason }
}

/// An I/O error holds the kind and the system's message, and no content
/// of the file.
fn failed(error: io::Error) -> StoreError {
    StoreError::Failed {
        source: Box::new(error),
    }
}

#[cfg(test)]
mod tests {
    use std::{os::unix::fs::symlink, path::Path};

    use super::*;

    const FIRST_TOKEN: &str = "fake-refresh-token-one";
    const SECOND_TOKEN: &str = "fake-refresh-token-two";
    const PERMISSION_BITS: u32 = 0o777;

    fn secret(value: &str) -> Secret {
        Secret::new(value.to_owned()).unwrap()
    }

    /// A directory of its own for one test, removed when the test ends.
    struct TestDir(PathBuf);

    impl TestDir {
        fn new(test_name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("seriousx-test-{}-{test_name}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            DirBuilder::new()
                .mode(DIRECTORY_MODE)
                .create(&path)
                .unwrap();
            Self(path)
        }

        fn join(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            // A failed clean-up must not hide the test's own result.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn mode_of(path: &Path) -> u32 {
        fs::symlink_metadata(path).unwrap().mode() & PERMISSION_BITS
    }

    fn make_directory(path: &Path, mode: u32) {
        DirBuilder::new().mode(mode).create(path).unwrap();
        // The umask of the test run must not change the mode under test.
        fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    }

    fn write_file(path: &Path, mode: u32, content: &[u8]) {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(path)
            .unwrap();
        file.set_permissions(Permissions::from_mode(mode)).unwrap();
        file.write_all(content).unwrap();
    }

    fn names_in(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn assert_insecure(result: Result<impl std::fmt::Debug, StoreError>) {
        assert!(
            matches!(result, Err(StoreError::Insecure { .. })),
            "{result:?}"
        );
    }

    #[test]
    fn two_sign_ins_are_kept_apart() {
        let directory = TestDir::new("apart");
        let one = FileStore::new(directory.0.clone());
        let two = FileStore::new_for(directory.0.clone(), "2");
        one.save(&secret(FIRST_TOKEN)).unwrap();
        two.save(&secret(SECOND_TOKEN)).unwrap();
        assert_eq!(names_in(&directory.0), ["refresh-token", "refresh-token-2"]);

        two.delete().unwrap();

        assert_eq!(one.load().unwrap().unwrap().expose(), FIRST_TOKEN);
        assert!(two.load().unwrap().is_none());
    }

    #[test]
    fn saves_loads_replaces_and_deletes() {
        let base = TestDir::new("round-trip");
        let directory = base.join("store");
        let store = FileStore::new(directory.clone());

        assert!(store.load().unwrap().is_none());

        store.save(&secret(FIRST_TOKEN)).unwrap();
        assert_eq!(store.load().unwrap().unwrap().expose(), FIRST_TOKEN);
        assert_eq!(mode_of(&directory), DIRECTORY_MODE);
        assert_eq!(mode_of(&directory.join(FILE_NAME)), FILE_MODE);

        store.save(&secret(SECOND_TOKEN)).unwrap();
        assert_eq!(store.load().unwrap().unwrap().expose(), SECOND_TOKEN);
        assert_eq!(mode_of(&directory.join(FILE_NAME)), FILE_MODE);
        assert_eq!(names_in(&directory), [FILE_NAME]);

        store.delete().unwrap();
        assert!(store.load().unwrap().is_none());
        assert!(names_in(&directory).is_empty());
        store.delete().unwrap();
    }

    #[test]
    fn save_creates_missing_parent_directories() {
        let base = TestDir::new("parents");
        let directory = base.join("one").join("two").join("store");
        let store = FileStore::new(directory.clone());

        store.save(&secret(FIRST_TOKEN)).unwrap();

        assert_eq!(mode_of(&directory), DIRECTORY_MODE);
        assert_eq!(mode_of(&base.join("one")), DIRECTORY_MODE);
        assert_eq!(store.load().unwrap().unwrap().expose(), FIRST_TOKEN);
    }

    #[test]
    fn a_left_temporary_file_does_not_stop_a_save() {
        let base = TestDir::new("left-temporary");
        let directory = base.join("store");
        make_directory(&directory, DIRECTORY_MODE);
        write_file(&directory.join("refresh-token.tmp"), FILE_MODE, b"half");
        let store = FileStore::new(directory.clone());

        store.save(&secret(FIRST_TOKEN)).unwrap();

        assert_eq!(store.load().unwrap().unwrap().expose(), FIRST_TOKEN);
        assert_eq!(names_in(&directory), [FILE_NAME]);
    }

    #[test]
    fn delete_removes_a_left_temporary_file() {
        let base = TestDir::new("delete-temporary");
        let directory = base.join("store");
        make_directory(&directory, DIRECTORY_MODE);
        write_file(&directory.join("refresh-token.tmp"), FILE_MODE, b"half");

        FileStore::new(directory.clone()).delete().unwrap();

        assert!(names_in(&directory).is_empty());
    }

    #[test]
    fn a_file_that_others_can_read_is_refused() {
        let base = TestDir::new("file-mode");
        let directory = base.join("store");
        make_directory(&directory, DIRECTORY_MODE);
        write_file(&directory.join(FILE_NAME), 0o640, FIRST_TOKEN.as_bytes());

        let result = FileStore::new(directory).load();

        assert_insecure(result);
    }

    #[test]
    fn a_directory_that_others_can_use_is_refused() {
        let base = TestDir::new("directory-mode");
        let directory = base.join("store");
        make_directory(&directory, 0o750);
        let store = FileStore::new(directory.clone());

        assert_insecure(store.save(&secret(FIRST_TOKEN)));
        assert!(names_in(&directory).is_empty());

        write_file(
            &directory.join(FILE_NAME),
            FILE_MODE,
            FIRST_TOKEN.as_bytes(),
        );
        assert_insecure(store.load());
    }

    #[test]
    fn a_symbolic_link_in_place_of_the_file_is_refused() {
        let base = TestDir::new("file-link");
        let directory = base.join("store");
        make_directory(&directory, DIRECTORY_MODE);
        let elsewhere = base.join("elsewhere");
        write_file(&elsewhere, FILE_MODE, FIRST_TOKEN.as_bytes());
        symlink(&elsewhere, directory.join(FILE_NAME)).unwrap();

        let result = FileStore::new(directory).load();

        assert_insecure(result);
    }

    #[test]
    fn a_symbolic_link_in_place_of_the_directory_is_refused() {
        let base = TestDir::new("directory-link");
        let real = base.join("real");
        make_directory(&real, DIRECTORY_MODE);
        write_file(&real.join(FILE_NAME), FILE_MODE, FIRST_TOKEN.as_bytes());
        let link = base.join("link");
        symlink(&real, &link).unwrap();
        let store = FileStore::new(link);

        assert_insecure(store.load());
        assert_insecure(store.save(&secret(SECOND_TOKEN)));
        assert_eq!(
            fs::read(real.join(FILE_NAME)).unwrap(),
            FIRST_TOKEN.as_bytes()
        );
    }

    #[test]
    fn a_file_that_is_no_token_is_refused_without_showing_it() {
        let too_long = vec![b't'; usize::try_from(MAX_TOKEN_BYTES).unwrap() + 1];
        let cases: [(&str, &[u8]); 3] = [
            ("too-long", &too_long),
            ("empty", b""),
            ("not-utf8", &[b't', b't', b't', 0xff, 0xfe]),
        ];
        for (name, content) in cases {
            let base = TestDir::new(name);
            let directory = base.join("store");
            make_directory(&directory, DIRECTORY_MODE);
            write_file(&directory.join(FILE_NAME), FILE_MODE, content);

            let error = FileStore::new(directory).load().unwrap_err();

            assert!(
                matches!(error, StoreError::InvalidStoredValue),
                "{name}: {error:?}"
            );
            assert!(!format!("{error} {error:?}").contains("ttt"), "{name}");
        }
    }

    #[test]
    fn a_missing_directory_holds_nothing() {
        let base = TestDir::new("missing");
        let store = FileStore::new(base.join("store"));

        assert!(store.load().unwrap().is_none());
        store.delete().unwrap();
        assert!(names_in(&base.0).is_empty());
    }
}
