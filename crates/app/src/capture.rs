//! Saves the console's raw replies while connecting, as material for test
//! fixtures.
//!
//! A reply holds network addresses, so the folder is created for the user
//! only where the system has such a mode, and no file is ever overwritten.

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::{
    fs::{DirBuilder, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

#[cfg(unix)]
const FOLDER_MODE: u32 = 0o700;
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

#[derive(Default)]
struct State {
    saved: usize,
    failure: Option<io::Error>,
}

/// A new folder that receives one file for each captured reply.
pub struct Capture {
    folder: PathBuf,
    state: Arc<Mutex<State>>,
}

impl Capture {
    /// Creates `folder`. A folder that exists is an error, so that a run
    /// never adds to, or replaces, the files of another run.
    pub fn create(folder: &Path) -> io::Result<Self> {
        folder_builder().create(folder)?;
        Ok(Self {
            folder: folder.to_owned(),
            state: Arc::default(),
        })
    }

    /// The folder of the files.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The function that saves the reply `name` as the file `<name>.json`.
    ///
    /// It cannot fail where it is called, inside a request. [`Self::finish`]
    /// reports the first failure.
    pub fn sink(&self) -> impl Fn(&'static str, &[u8]) + Send + Sync + 'static {
        let folder = self.folder.clone();
        let state = Arc::clone(&self.state);
        move |name, body| {
            let result = save(&folder.join(format!("{name}.json")), body);
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            match result {
                Ok(()) => state.saved += 1,
                Err(error) => {
                    state.failure.get_or_insert(error);
                }
            }
        }
    }

    /// The number of replies saved, or the first failure.
    pub fn finish(self) -> io::Result<usize> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match state.failure.take() {
            Some(error) => Err(error),
            None => Ok(state.saved),
        }
    }
}

/// Creates a folder that only the user can open, where the system has such
/// a mode. On Windows the folder takes the access rules of its parent.
#[cfg(unix)]
fn folder_builder() -> DirBuilder {
    let mut builder = DirBuilder::new();
    builder.mode(FOLDER_MODE);
    builder
}

#[cfg(not(unix))]
fn folder_builder() -> DirBuilder {
    DirBuilder::new()
}

fn save(path: &Path, body: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(FILE_MODE);
    options.open(path)?.write_all(body)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A path in the temporary folder of the system that does not exist.
    /// The folder that a test creates there is removed when this is dropped.
    struct NewPath(PathBuf);

    impl NewPath {
        fn new(test_name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "seriousx-test-capture-{}-{test_name}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for NewPath {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn each_reply_is_saved_as_a_file_with_its_name() {
        let path = NewPath::new("saved");
        let capture = Capture::create(&path.0).unwrap();
        let sink = capture.sink();

        sink("sdp-answer", br#"{"exchangeResponse":"{}"}"#);
        sink("ice-candidates", b"[]");

        assert_eq!(capture.folder(), path.0);
        assert_eq!(capture.finish().unwrap(), 2);
        assert_eq!(
            fs::read(path.0.join("sdp-answer.json")).unwrap(),
            br#"{"exchangeResponse":"{}"}"#
        );
        assert_eq!(fs::read(path.0.join("ice-candidates.json")).unwrap(), b"[]");
    }

    #[test]
    fn a_folder_that_exists_is_refused_and_left_as_it_is() {
        let path = NewPath::new("exists");
        fs::create_dir(&path.0).unwrap();
        fs::write(path.0.join("sdp-answer.json"), b"earlier").unwrap();

        let error = Capture::create(&path.0).err().unwrap();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(
            fs::read(path.0.join("sdp-answer.json")).unwrap(),
            b"earlier"
        );
    }

    #[test]
    fn a_second_reply_with_the_same_name_is_a_failure_and_replaces_nothing() {
        let path = NewPath::new("twice");
        let capture = Capture::create(&path.0).unwrap();
        let sink = capture.sink();

        sink("sdp-answer", b"first");
        sink("sdp-answer", b"second");

        assert_eq!(
            capture.finish().unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(path.0.join("sdp-answer.json")).unwrap(), b"first");
    }

    #[test]
    fn a_run_without_a_reply_saves_nothing() {
        let path = NewPath::new("nothing");
        let capture = Capture::create(&path.0).unwrap();

        assert_eq!(capture.finish().unwrap(), 0);
        assert_eq!(fs::read_dir(&path.0).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn the_folder_and_its_files_are_for_the_user_only() {
        use std::os::unix::fs::PermissionsExt;

        let path = NewPath::new("modes");
        let capture = Capture::create(&path.0).unwrap();
        capture.sink()("sdp-answer", b"{}");

        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path.0), 0o700);
        assert_eq!(mode(&path.0.join("sdp-answer.json")), 0o600);
    }
}
