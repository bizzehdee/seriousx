//! The system's folder chooser, for the recordings folder of the
//! settings screen.

use std::{future::Future, path::PathBuf, pin::Pin};

use winit::window::Window;

#[cfg(not(target_os = "android"))]
use crate::{recording, text};

/// The system's folder chooser, open for the recordings folder: the
/// folder chosen, or none when the user closed it.
pub(crate) type FolderPick = Pin<Box<dyn Future<Output = Option<PathBuf>> + Send>>;

/// Waits for the folder chooser, if one is open; never ends otherwise.
pub(crate) async fn next_pick(pick: &mut Option<FolderPick>) -> Option<PathBuf> {
    match pick {
        Some(pick) => pick.await,
        None => std::future::pending().await,
    }
}

/// Android's chooser gives no path that a file can be made in, so the app
/// keeps to its own folders (#267).
#[cfg(target_os = "android")]
pub(crate) fn pick_folder(_: &Window, _: Option<PathBuf>) -> FolderPick {
    Box::pin(std::future::ready(None))
}

/// Opens the system's folder chooser over `window`, at `folder` or else
/// at the Videos folder.
#[cfg(not(target_os = "android"))]
pub(crate) fn pick_folder(window: &Window, folder: Option<PathBuf>) -> FolderPick {
    let mut dialog = rfd::AsyncFileDialog::new()
        .set_title(text::settings_folder_chooser())
        .set_parent(window);
    if let Some(folder) = folder.or_else(recording::folder) {
        dialog = dialog.set_directory(folder);
    }
    let picked = dialog.pick_folder();
    Box::pin(async { Some(picked.await?.path().to_path_buf()) })
}
