//! What the "Captures" tab has done off the drawing thread (#261): reading
//! the folders and the pictures, and what the desktop does with a file.
//! Each has a thread of its own that nothing waits for: a desktop's program
//! can go on until the user closes it.

use std::{collections::HashSet, path::PathBuf, thread};

use seriousx_file_actions as file_actions;
use tokio::sync::mpsc;

use crate::{
    captures::{self, Capture},
    game_art::Picture,
};

/// The most pictures read at a time.
const MAX_READS: usize = 2;

/// What the desktop is asked to do with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileAction {
    Open,
    ShowInFolder,
    MoveToBin,
}

/// What the tab wants done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Wanted {
    List,
    Picture(PathBuf),
    Act(FileAction, PathBuf),
}

/// What was done.
#[derive(Debug)]
pub(crate) enum Done {
    /// The captures, and whether a folder could not be read.
    Listed(Vec<Capture>, bool),
    Picture(PathBuf, Option<Picture>),
    /// Whether the desktop did it.
    Acted(FileAction, PathBuf, bool),
}

pub(crate) struct CaptureWork {
    done: mpsc::UnboundedSender<Done>,
    results: mpsc::UnboundedReceiver<Done>,
    /// The pictures being read.
    reading: HashSet<PathBuf>,
}

impl CaptureWork {
    pub(crate) fn new() -> Self {
        let (done, results) = mpsc::unbounded_channel();
        Self {
            done,
            results,
            reading: HashSet::new(),
        }
    }

    /// Starts what is `wanted`; `folders` gives where the captures are. A
    /// picture beyond those that can be read now is wanted again by the next
    /// frame that lacks it.
    pub(crate) fn start(&mut self, wanted: Vec<Wanted>, folders: impl Fn() -> Vec<PathBuf>) {
        for one in wanted {
            match one {
                Wanted::List => {
                    let folders = folders();
                    self.spawn(move || {
                        let (captures, failed) = captures::list(&folders);
                        Done::Listed(captures, failed)
                    });
                }
                Wanted::Picture(path) => {
                    if self.reading.len() < MAX_READS && self.reading.insert(path.clone()) {
                        self.spawn(move || {
                            let picture = captures::picture(&path);
                            Done::Picture(path, picture)
                        });
                    }
                }
                Wanted::Act(action, path) => self.spawn(move || {
                    let done = act(action, &path);
                    Done::Acted(action, path, done)
                }),
            }
        }
    }

    fn spawn(&self, work: impl FnOnce() -> Done + Send + 'static) {
        let done = self.done.clone();
        thread::spawn(move || {
            // The window has closed when nothing takes it.
            let _ = done.send(work());
        });
    }

    /// The next that ends.
    pub(crate) async fn next(&mut self) -> Done {
        match self.results.recv().await {
            Some(done) => {
                if let Done::Picture(path, _) = &done {
                    self.reading.remove(path);
                }
                done
            }
            // Never, as a sender is kept here.
            None => std::future::pending().await,
        }
    }
}

/// Has the desktop do `action` with the file at `path`. True when it did.
fn act(action: FileAction, path: &std::path::Path) -> bool {
    if !captures::is_file(path) {
        tracing::info!(?action, "a capture is not there any more");
        return false;
    }
    let result = match action {
        FileAction::Open => file_actions::open(path),
        FileAction::ShowInFolder => file_actions::show_in_folder(path),
        FileAction::MoveToBin => file_actions::move_to_bin(path),
    };
    match result {
        Ok(()) => {
            tracing::info!(?action, "the desktop took a capture");
            true
        }
        Err(error) => {
            tracing::warn!(?action, %error, "the desktop did not take a capture");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::captures::tests::folder;

    #[tokio::test]
    async fn the_folders_and_few_pictures_are_read_and_a_file_that_went_is_told_of() {
        let folder = folder("work");
        for second in 0..4 {
            let name = format!("seriousx-screenshot-20261226-10111{second}.png");
            fs::write(folder.join(name), "no picture").unwrap();
        }
        let mut work = CaptureWork::new();
        work.start(vec![Wanted::List], || vec![folder.clone()]);
        let Done::Listed(listed, false) = work.next().await else {
            panic!("the folder was not read");
        };
        assert_eq!(listed.len(), 4);

        let pictures = || listed.iter().map(|one| Wanted::Picture(one.path.clone()));
        work.start(pictures().collect(), Vec::new);
        work.start(pictures().collect(), Vec::new);
        assert_eq!(work.reading.len(), MAX_READS);
        for _ in 0..MAX_READS {
            assert!(matches!(work.next().await, Done::Picture(_, None)));
        }
        assert!(work.reading.is_empty());

        fs::remove_dir_all(&folder).unwrap();
        for action in [
            FileAction::Open,
            FileAction::ShowInFolder,
            FileAction::MoveToBin,
        ] {
            let gone = listed[0].path.clone();
            work.start(vec![Wanted::Act(action, gone.clone())], Vec::new);
            let Done::Acted(did, path, false) = work.next().await else {
                panic!("{action:?} was done with a file that is not there");
            };
            assert_eq!((did, path), (action, gone));
        }
    }
}
