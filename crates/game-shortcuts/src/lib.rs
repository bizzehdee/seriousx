//! Shortcuts that start SeriousX with one game (#257): an entry of the
//! applications menu on Linux and other Unix systems, an icon on the
//! desktop on Windows.
//!
//! A game's name comes from a service and goes into a file that the system
//! runs, so it is only ever a label: the command holds the program's path
//! and arguments of letters, digits and dashes. Only a file that names its
//! game as one of ours is replaced or removed.
//! It knows no other crate of the project.

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(not(windows))]
mod desktop_entry;
#[cfg_attr(not(windows), allow(dead_code))]
mod windows_forms;
#[cfg(windows)]
mod windows_link;

use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[cfg(not(windows))]
use desktop_entry as system;
#[cfg(windows)]
use windows_link as system;

/// The folder of the shortcuts' icons, in the client's own folder.
const ICONS: &str = "shortcut-icons";
/// The longest ID or argument, in bytes.
const MAX_ARGUMENT: usize = 128;

/// Why a shortcut was not made or removed.
#[derive(Debug, thiserror::Error)]
pub enum ShortcutError {
    #[error("a file could not be written or deleted: {0}")]
    File(#[from] io::Error),
    #[error("a file with the shortcut's name is not one of SeriousX's")]
    NotOurs,
    #[error("an ID or argument has characters that a shortcut does not take")]
    Argument,
    #[error("the program's path cannot stand in a shortcut")]
    Program,
    #[cfg(windows)]
    #[error("Windows refused the shortcut: {0}")]
    Windows(#[from] windows::core::Error),
}

/// A game that a shortcut starts.
#[derive(Debug, Clone, Copy)]
pub struct Game<'a> {
    /// Its product ID, which names its shortcut.
    pub id: &'a str,
    /// The shortcut's label.
    pub name: &'a str,
    /// What the program is given to start it.
    pub arguments: &'a [&'a str],
    /// Its picture, as a PNG of at most 256 pixels each way.
    pub icon: Option<&'a [u8]>,
}

/// The user's shortcuts.
#[derive(Debug, Clone)]
pub struct Shortcuts {
    /// Where the shortcuts are.
    folder: PathBuf,
    /// Where their icons are.
    icons: PathBuf,
}

impl Shortcuts {
    /// Those in the menu of `data_folder`, the user's data folder.
    #[cfg(not(windows))]
    pub fn in_menu_of(data_folder: &Path) -> Self {
        Self {
            folder: data_folder.join("applications"),
            icons: data_folder.join("seriousx").join(ICONS),
        }
    }

    /// Those on the user's desktop, with their icons in `own_folder`, the
    /// client's folder.
    #[cfg(windows)]
    pub fn on_desktop(own_folder: &Path) -> Result<Self, ShortcutError> {
        Ok(Self {
            folder: windows_link::desktop()?,
            icons: own_folder.join(ICONS),
        })
    }

    /// Whether the game `id`, named `name`, has a shortcut of ours.
    pub fn exists(&self, id: &str, name: &str) -> bool {
        is_argument(id) && system::owner(&self.path(id, name)).as_deref() == Some(id)
    }

    /// Makes the shortcut of `game`, which starts `program`, in place of the
    /// one it has.
    pub fn create(&self, game: &Game<'_>, program: &Path) -> Result<(), ShortcutError> {
        if !is_argument(game.id) || !game.arguments.iter().all(|one| is_argument(one)) {
            return Err(ShortcutError::Argument);
        }
        let path = self.path(game.id, game.name);
        self.is_ours_or_free(&path, game.id)?;
        let icon = match game.icon {
            Some(png) => Some(self.save_icon(game.id, png)?),
            None => None,
        };
        fs::create_dir_all(&self.folder)?;
        system::write(&path, game, program, icon.as_deref())
    }

    /// Removes the shortcut of the game `id`, named `name`, and its icon.
    pub fn remove(&self, id: &str, name: &str) -> Result<(), ShortcutError> {
        if !is_argument(id) {
            return Err(ShortcutError::Argument);
        }
        let path = self.path(id, name);
        self.is_ours_or_free(&path, id)?;
        missing_is_fine(fs::remove_file(path))?;
        missing_is_fine(fs::remove_file(self.icon_path(id)))?;
        Ok(())
    }

    fn path(&self, id: &str, name: &str) -> PathBuf {
        self.folder.join(system::file_name(id, name))
    }

    fn icon_path(&self, id: &str) -> PathBuf {
        self.icons.join(format!("{id}.{}", system::ICON_TYPE))
    }

    fn save_icon(&self, id: &str, png: &[u8]) -> Result<PathBuf, ShortcutError> {
        let path = self.icon_path(id);
        fs::create_dir_all(&self.icons)?;
        fs::write(&path, system::icon_file(png))?;
        Ok(path)
    }

    /// An error when a file at `path` is not the shortcut of the game `id`.
    fn is_ours_or_free(&self, path: &Path, id: &str) -> Result<(), ShortcutError> {
        // A link counts, whatever it points at.
        let free = path.symlink_metadata().is_err();
        if free || system::owner(path).as_deref() == Some(id) {
            Ok(())
        } else {
            Err(ShortcutError::NotOurs)
        }
    }
}

/// Whether `text` needs no quotes on any system.
fn is_argument(text: &str) -> bool {
    (1..=MAX_ARGUMENT).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn missing_is_fine(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}
