//! The system's folder chooser, for the recordings folder of the
//! settings screen.

use std::{future::Future, path::PathBuf, pin::Pin};

use winit::window::Window;

use crate::{recording, text};

/// The system's folder chooser, open for the recordings folder: the
/// folder chosen, or none when the user closed it.
pub(crate) type FolderPick = Pin<Box<dyn Future<Output = Option<rfd::FileHandle>> + Send>>;

/// Waits for the folder chooser, if one is open; never ends otherwise.
pub(crate) async fn next_pick(pick: &mut Option<FolderPick>) -> Option<rfd::FileHandle> {
    match pick {
        Some(pick) => pick.await,
        None => std::future::pending().await,
    }
}

/// Opens the system's folder chooser over `window`, at `folder` or else
/// at the Videos folder.
pub(crate) fn pick_folder(window: &Window, folder: Option<PathBuf>) -> FolderPick {
    let mut dialog = rfd::AsyncFileDialog::new()
        .set_title(text::settings_folder_chooser())
        .set_parent(window);
    if let Some(folder) = folder.or_else(recording::folder) {
        dialog = dialog.set_directory(folder);
    }
    Box::pin(dialog.pick_folder())
}
