//! The console of the last session that showed a picture, which the
//! console picker can start a session on by itself (T134).

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::{state_file, user_dirs, window_mode};

/// The state file's name, in the client's state folder.
const FILE_NAME: &str = "session.toml";

/// The state file's content.
#[derive(Deserialize)]
struct StateFile {
    last_console: String,
}

/// The state file in the user's state folder, if the system names one.
pub(crate) fn default_path() -> Option<PathBuf> {
    user_dirs::user_state_dir(crate::user_dirs::environment).map(|dir| state_file(&dir))
}

/// Remembers `server_id` in the user's state folder; a failure is only
/// logged, as the session goes on without it.
pub(crate) fn remember(server_id: &str) {
    let Some(path) = default_path() else {
        return;
    };
    if let Err(error) = save(&path, server_id) {
        tracing::info!(kind = ?error.kind(), "the last console could not be remembered");
    }
}

/// Forgets the console kept in `folder`, the client's state folder, as the
/// user signed out; a failure is only logged.
pub(crate) fn forget_in(folder: &Path) {
    if let Err(error) = state_file::delete(&folder.join(FILE_NAME)) {
        tracing::warn!(kind = ?error.kind(), "the last console could not be forgotten");
    }
}

/// The path of the state file in the client's state folder `state_dir`,
/// next to the window's.
pub(crate) fn state_file(state_dir: &Path) -> PathBuf {
    state_dir.join("seriousx").join(FILE_NAME)
}

/// The server ID remembered at `path`: none when there is none, and, with a
/// note in the log, when the file cannot be read or holds anything else.
/// The ID itself is never logged.
pub(crate) fn load(path: &Path) -> Option<String> {
    match fs::read_to_string(path) {
        Ok(text) => {
            let parsed = toml_edit::de::from_str::<StateFile>(&text).ok();
            if parsed.is_none() {
                tracing::info!("the session state file holds no console");
            }
            parsed.map(|file| file.last_console)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            tracing::info!(kind = ?error.kind(), "the session state file could not be read");
            None
        }
    }
}

/// Remembers `server_id` at `path`, through a temporary file renamed over
/// it.
pub(crate) fn save(path: &Path, server_id: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        window_mode::folder_builder().create(folder)?;
    }
    let temporary = path.with_extension("toml.new");
    // A TOML string, quoted and escaped, whatever the ID holds.
    let text = format!("last_console = {}\n", toml_edit::Value::from(server_id));
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder in the temporary folder of the system that does not exist,
    /// removed when this is dropped.
    struct NewFolder(PathBuf);

    impl NewFolder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "seriousx-last-console-{}-{name}",
                std::process::id()
            ));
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
    fn a_saved_console_is_loaded_and_no_temporary_file_is_left() {
        let folder = NewFolder::new("saved");
        let path = state_file(&folder.0);

        save(&path, "F4000000000001").unwrap();
        save(&path, "an \"odd\" id").unwrap();

        assert_eq!(load(&path).as_deref(), Some("an \"odd\" id"));
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, [FILE_NAME]);
    }

    #[test]
    fn a_missing_or_invalid_file_gives_none() {
        let folder = NewFolder::new("invalid");
        let path = state_file(&folder.0);
        assert_eq!(load(&path), None);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "last_console = 3").unwrap();

        assert_eq!(load(&path), None);
    }

    #[cfg(unix)]
    #[test]
    fn the_state_folder_is_the_users_alone() {
        use std::os::unix::fs::PermissionsExt;
        let folder = NewFolder::new("mode");
        let path = state_file(&folder.0);

        save(&path, "F4000000000001").unwrap();

        let mode = fs::metadata(path.parent().unwrap())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
    }
}
