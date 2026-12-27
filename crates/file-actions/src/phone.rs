//! What Android does with a file of the app's.

use std::{fs, path::Path};

use crate::ActionError;

pub(crate) fn open(path: &Path) -> Result<(), ActionError> {
    seriousx_android_host::open_file(path.to_str().ok_or(ActionError::Path)?);
    Ok(())
}

/// No app of Android's shows a folder for another.
pub(crate) fn show_in_folder(_: &Path) -> Result<(), ActionError> {
    Err(ActionError::Failed)
}

pub(crate) fn move_to_bin(path: &Path) -> Result<(), ActionError> {
    fs::remove_file(path)?;
    Ok(())
}
