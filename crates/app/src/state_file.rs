//! The rules of the lists of games kept in the client's state folder (#212,
//! #236). They say what the user plays: on Unix the folder and the files are
//! the user's alone, and nothing of them is logged beyond a failure's kind.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
};

#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;

use serde::{Serialize, de::DeserializeOwned};

use crate::window_mode;

/// The mode of a file that only the user can read, where the system has
/// modes.
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

/// What the JSON file at `path` holds: empty when there is none, and, with
/// a note in the log, when it cannot be read or parsed.
pub(crate) fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            tracing::info!("a library file could not be parsed; it counts as empty");
            T::default()
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => T::default(),
        Err(error) => {
            tracing::info!(kind = ?error.kind(), "a library file could not be read");
            T::default()
        }
    }
}

/// Writes `value` as JSON through a file beside `path`, renamed over it.
/// Makes the folder when there is none.
pub(crate) fn save(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let folder = path
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    window_mode::folder_builder().create(folder)?;
    let body = serde_json::to_vec(value).map_err(io::Error::other)?;
    let temporary = path.with_extension("json.new");
    let _ = fs::remove_file(&temporary);
    write_private(&temporary, &body)?;
    fs::rename(&temporary, path)
}

/// Writes `body` to `path`, replacing it, as a file only the user can read
/// where the system has modes.
pub(crate) fn write_private(path: &Path, body: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(FILE_MODE);
    options.open(path)?.write_all(body)
}

/// Deletes the file at `path`. None to delete is not an error.
pub(crate) fn delete(path: &Path) -> io::Result<()> {
    missing_is_fine(fs::remove_file(path))
}

/// Deletes the folder at `path` and what is in it. None to delete is not an
/// error.
pub(crate) fn delete_folder(path: &Path) -> io::Result<()> {
    missing_is_fine(fs::remove_dir_all(path))
}

fn missing_is_fine(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;

    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// A folder in the temporary folder of the system that does not exist,
    /// removed when this is dropped.
    pub(crate) struct NewFolder(pub(crate) PathBuf);

    impl NewFolder {
        pub(crate) fn new(name: &str) -> Self {
            // Copies of a test can run at the same time (#294).
            static NUMBER: AtomicUsize = AtomicUsize::new(0);
            let number = NUMBER.fetch_add(1, Ordering::Relaxed);
            let process = std::process::id();
            let path = std::env::temp_dir().join(format!("seriousx-{process}-{number}-{name}"));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for NewFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn folders_of_one_name_are_apart() {
        let (one, other) = (NewFolder::new("same"), NewFolder::new("same"));
        fs::create_dir(&one.0).unwrap();
        drop(other);
        assert!(one.0.exists());
    }

    #[test]
    fn a_file_is_replaced_whole_and_a_missing_or_broken_one_is_empty() {
        let folder = NewFolder::new("state-file");
        let path = folder.0.join("list.json");
        assert!(load::<Vec<u32>>(&path).is_empty());
        save(&path, &[1, 2, 3]).unwrap();
        save(&path, &[4]).unwrap();
        assert_eq!(load::<Vec<u32>>(&path), [4]);
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1);
        fs::write(&path, "{ not json").unwrap();
        assert!(load::<Vec<u32>>(&path).is_empty());
        delete(&path).unwrap();
        delete(&path).unwrap();
        assert!(!path.exists());
    }
}
