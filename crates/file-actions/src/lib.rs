//! What the desktop does with a file of the user's (#261): opens it in the
//! program for its kind, shows it in its folder, and moves it to the bin.
//! Each call can take its time, so none is for a thread that draws.
//! It knows no other crate of the project.

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(not(windows))]
mod desktop;
#[cfg(windows)]
mod shell;

use std::{io, path::Path};

#[cfg(not(windows))]
use desktop as system;
#[cfg(windows)]
use shell as system;

/// Why the desktop did not do it. It holds no path.
#[derive(Debug, thiserror::Error)]
pub enum ActionError {
    #[error("the path is not a full one")]
    Path,
    #[error("the system's program could not be started: {0}")]
    Start(#[from] io::Error),
    #[error("the system's program failed")]
    Failed,
    #[cfg(windows)]
    #[error("Windows refused: {0}")]
    Windows(#[from] windows::core::Error),
}

/// Opens the file at `path` in the program that the user has for its kind.
pub fn open(path: &Path) -> Result<(), ActionError> {
    system::open(full(path)?)
}

/// Shows the file at `path`, marked, in the system's file manager.
pub fn show_in_folder(path: &Path) -> Result<(), ActionError> {
    system::show_in_folder(full(path)?)
}

/// Moves the file at `path` to the system's bin. It is never deleted
/// instead: without a bin this fails, or Windows asks the user.
pub fn move_to_bin(path: &Path) -> Result<(), ActionError> {
    system::move_to_bin(full(path)?)
}

/// `path` when it is a full one, which no program takes for an option.
fn full(path: &Path) -> Result<&Path, ActionError> {
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(ActionError::Path)
    }
}
