//! Saves the console's raw replies while connecting, as material for test
//! fixtures.
//!
//! A reply holds network addresses, so the folder is created for the user
//! only where the system has such a mode, and no file is ever overwritten.

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::{
    collections::HashMap,
    fs::{DirBuilder, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

#[cfg(unix)]
const FOLDER_MODE: u32 = 0o700;
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

/// The most messages of the console that one run saves, so that a console
/// cannot fill the disk.
const MAX_MESSAGES: usize = 100;
/// The most replies that one run saves. A poll sends the same request many
/// times, so a run that waits long could otherwise fill the disk.
const MAX_REPLIES: usize = 100;

#[derive(Default)]
struct State {
    saved: Saved,
    messages: usize,
    replies: usize,
    /// How many replies of each name were saved.
    names: HashMap<&'static str, usize>,
    failure: Option<io::Error>,
}

impl State {
    fn note(&mut self, result: io::Result<()>) {
        match result {
            Ok(()) => self.saved.files += 1,
            Err(error) => {
                self.failure.get_or_insert(error);
            }
        }
    }
}

/// What a run saved.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Saved {
    /// The number of files written.
    pub files: usize,
    /// The number of console messages that came after the limit of one run.
    pub messages_left_out: usize,
    /// The number of replies that came after the limit of one run.
    pub replies_left_out: usize,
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
    /// A later reply of the same name is saved as `<name>-2.json`, then
    /// `<name>-3.json`, and so on. A reply after the limit of one run is
    /// counted and not saved.
    ///
    /// It cannot fail where it is called, inside a request. [`Self::finish`]
    /// reports the first failure.
    pub fn sink(&self) -> impl Fn(&'static str, &[u8]) + Send + Sync + 'static {
        let folder = self.folder.clone();
        let state = Arc::clone(&self.state);
        move |name, body| {
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.replies == MAX_REPLIES {
                state.saved.replies_left_out += 1;
                return;
            }
            state.replies += 1;
            let count = state.names.entry(name).or_default();
            *count += 1;
            let file = match *count {
                1 => format!("{name}.json"),
                count => format!("{name}-{count}.json"),
            };
            let result = save(&folder.join(file), body);
            state.note(result);
        }
    }

    /// Saves a message of the console as the file `message-<number>.json`,
    /// numbered in arrival order. A message after the limit of one run is
    /// counted and not saved.
    pub fn save_message(&self, body: &[u8]) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.messages == MAX_MESSAGES {
            state.saved.messages_left_out += 1;
            return;
        }
        state.messages += 1;
        let name = format!("message-{:03}.json", state.messages);
        let result = save(&self.folder.join(name), body);
        state.note(result);
    }

    /// What was saved, or the first failure.
    pub fn finish(self) -> io::Result<Saved> {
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
        assert_eq!(capture.finish().unwrap().files, 2);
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
    fn a_later_reply_with_the_same_name_is_numbered_and_replaces_nothing() {
        let path = NewPath::new("twice");
        let capture = Capture::create(&path.0).unwrap();
        let sink = capture.sink();

        sink("session-state", b"first");
        sink("session-state", b"second");
        sink("session-state", b"third");

        assert_eq!(capture.finish().unwrap().files, 3);
        assert_eq!(
            fs::read(path.0.join("session-state.json")).unwrap(),
            b"first"
        );
        assert_eq!(
            fs::read(path.0.join("session-state-2.json")).unwrap(),
            b"second"
        );
        assert_eq!(
            fs::read(path.0.join("session-state-3.json")).unwrap(),
            b"third"
        );
    }

    #[test]
    fn the_replies_after_the_limit_of_one_run_are_counted_and_not_saved() {
        let path = NewPath::new("reply-limit");
        let capture = Capture::create(&path.0).unwrap();
        let sink = capture.sink();

        for _ in 0..MAX_REPLIES + 3 {
            sink("device-code-token", b"{}");
        }
        capture.save_message(b"{}");

        assert_eq!(
            capture.finish().unwrap(),
            Saved {
                files: MAX_REPLIES + 1,
                messages_left_out: 0,
                replies_left_out: 3
            }
        );
        assert!(path.0.join("device-code-token-100.json").exists());
        assert!(!path.0.join("device-code-token-101.json").exists());
        assert!(path.0.join("message-001.json").exists());
    }

    #[test]
    fn the_messages_of_the_console_are_numbered_in_arrival_order() {
        let path = NewPath::new("messages");
        let capture = Capture::create(&path.0).unwrap();

        capture.save_message(b"first");
        capture.sink()("sdp-answer", b"{}");
        capture.save_message(b"second");

        assert_eq!(
            capture.finish().unwrap(),
            Saved {
                files: 3,
                messages_left_out: 0,
                replies_left_out: 0
            }
        );
        assert_eq!(fs::read(path.0.join("message-001.json")).unwrap(), b"first");
        assert_eq!(
            fs::read(path.0.join("message-002.json")).unwrap(),
            b"second"
        );
    }

    #[test]
    fn the_messages_after_the_limit_of_one_run_are_counted_and_not_saved() {
        let path = NewPath::new("limit");
        let capture = Capture::create(&path.0).unwrap();

        for _ in 0..MAX_MESSAGES + 2 {
            capture.save_message(b"{}");
        }

        assert_eq!(
            capture.finish().unwrap(),
            Saved {
                files: MAX_MESSAGES,
                messages_left_out: 2,
                replies_left_out: 0
            }
        );
        assert_eq!(fs::read_dir(&path.0).unwrap().count(), MAX_MESSAGES);
        assert!(path.0.join("message-100.json").exists());
        assert!(!path.0.join("message-101.json").exists());
    }

    #[test]
    fn a_run_without_a_reply_saves_nothing() {
        let path = NewPath::new("nothing");
        let capture = Capture::create(&path.0).unwrap();

        assert_eq!(capture.finish().unwrap(), Saved::default());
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
