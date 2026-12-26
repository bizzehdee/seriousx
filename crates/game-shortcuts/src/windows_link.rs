//! Icons on the Windows desktop: shell links, which the shell itself reads
//! and writes.

use std::{
    path::{Path, PathBuf},
    thread,
};

use windows::{
    Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
        },
        UI::Shell::{
            FOLDERID_Desktop, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
        },
    },
    core::{HSTRING, Interface},
};

use crate::{Game, ShortcutError, windows_forms};

pub(crate) const ICON_TYPE: &str = "ico";
/// What a link's description starts with when it is ours; the game's ID
/// follows. It shows when the pointer rests on the icon.
const DESCRIPTION: &str = "SeriousX, game ";
/// The longest description that Windows gives, in UTF-16 units.
const MAX_DESCRIPTION: usize = 1024;

pub(crate) fn file_name(_id: &str, name: &str) -> String {
    windows_forms::link_name(name)
}

pub(crate) fn icon_file(png: &[u8]) -> Vec<u8> {
    windows_forms::icon(png)
}

/// The user's desktop, wherever it was moved to.
pub(crate) fn desktop() -> Result<PathBuf, ShortcutError> {
    // SAFETY: the ID is a constant of the system, and no token means the
    // user's own.
    let text = unsafe { SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)? };
    // SAFETY: the call gave a string that ends in a zero.
    let path = unsafe { text.to_string() };
    // SAFETY: the caller frees the string, once, as the call's contract
    // says; `path` is a copy.
    unsafe { CoTaskMemFree(Some(text.as_ptr().cast())) };
    path.map(PathBuf::from).map_err(|_| ShortcutError::Program)
}

/// The game that the link at `path` is ours for.
pub(crate) fn owner(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let path = HSTRING::from(path);
    let description = with_link(move |link| {
        let file: IPersistFile = link.cast()?;
        let mut text = [0_u16; MAX_DESCRIPTION];
        // SAFETY: the path ends in a zero, and the buffer outlives the call,
        // which is told its length.
        unsafe {
            file.Load(&path, STGM_READ)?;
            link.GetDescription(&mut text)?;
        }
        let end = text.iter().position(|unit| *unit == 0);
        Ok(String::from_utf16_lossy(&text[..end.unwrap_or(text.len())]))
    })
    .ok()?;
    description.strip_prefix(DESCRIPTION).map(str::to_owned)
}

pub(crate) fn write(
    path: &Path,
    game: &Game<'_>,
    program: &Path,
    icon: Option<&Path>,
) -> Result<(), ShortcutError> {
    if !program.is_absolute() {
        return Err(ShortcutError::Program);
    }
    let target = HSTRING::from(program);
    // They need no quotes: letters, digits and dashes.
    let arguments = HSTRING::from(game.arguments.join(" "));
    let description = HSTRING::from(format!("{DESCRIPTION}{}", game.id));
    let icon = HSTRING::from(icon.unwrap_or(program));
    let path = HSTRING::from(path);
    with_link(move |link| {
        // SAFETY: every string ends in a zero and outlives the calls.
        unsafe {
            link.SetPath(&target)?;
            link.SetArguments(&arguments)?;
            link.SetDescription(&description)?;
            link.SetIconLocation(&icon, 0)?;
            link.cast::<IPersistFile>()?.Save(&path, true)
        }
    })
}

/// Gives a new shell link to `work`, on a thread of its own: the caller's
/// may have started COM in another way.
fn with_link<T: Send + 'static>(
    work: impl FnOnce(&IShellLinkW) -> windows::core::Result<T> + Send + 'static,
) -> Result<T, ShortcutError> {
    let done = thread::spawn(move || {
        // SAFETY: a new thread, which stops COM again below.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        // SAFETY: COM runs on this thread, and the class and the interface
        // are the system's pair.
        let link: windows::core::Result<IShellLinkW> =
            unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) };
        // The link is dropped here, before COM stops.
        let result = link.and_then(|link| work(&link));
        // SAFETY: started above, on this thread.
        unsafe { CoUninitialize() };
        result
    });
    match done.join() {
        Ok(result) => Ok(result?),
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::Shortcuts;

    #[test]
    fn a_link_is_made_found_and_removed_and_a_foreign_one_stays() {
        let name = format!("seriousx-shortcuts-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let shortcuts = Shortcuts {
            folder: folder.join("desktop"),
            icons: folder.join("icons"),
        };
        let game = Game {
            id: "AAA1",
            name: "Contoso: Racing",
            arguments: &["play", "--cloud", "AAA1"],
            icon: Some(b"png"),
        };
        let program = std::env::current_exe().unwrap();
        for _ in 0..2 {
            shortcuts.create(&game, &program).unwrap();
            assert!(shortcuts.exists("AAA1", game.name));
        }
        assert!(!shortcuts.exists("BBB2", game.name));
        let other = Game { id: "BBB2", ..game };
        let refused = shortcuts.create(&other, &program);
        assert!(matches!(refused, Err(ShortcutError::NotOurs)));

        shortcuts.remove("AAA1", game.name).unwrap();
        assert!(!shortcuts.exists("AAA1", game.name));
        let foreign = folder.join("desktop").join("Contoso Racing.lnk");
        fs::write(&foreign, "not a link").unwrap();
        let refused = shortcuts.remove("AAA1", game.name);
        assert!(matches!(refused, Err(ShortcutError::NotOurs)));
        assert!(foreign.exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_desktop_is_a_folder_with_a_full_path() {
        assert!(desktop().unwrap().is_absolute());
    }
}
