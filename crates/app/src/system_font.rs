//! A monospace font of the operating system, for the UI. The client
//! bundles no font.

use std::{
    env,
    ffi::OsString,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

/// A font file larger than this is not read: the fonts searched for are a
/// few hundred kilobytes.
const MAX_FONT_BYTES: u64 = 16 * 1024 * 1024;

/// In the `Fonts` folder of Windows: Consolas, Lucida Console, Courier New.
const WINDOWS_FONTS: [&str; 3] = ["consola.ttf", "lucon.ttf", "cour.ttf"];

/// Android's own.
const ANDROID_FONT: &str = "/system/fonts/DroidSansMono.ttf";

/// Under a data folder of the XDG Base Directory specification: DejaVu Sans
/// Mono and Liberation Mono, where Debian and Ubuntu, Fedora, and Arch put
/// them.
const XDG_FONTS: [&str; 6] = [
    "fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf",
    "fonts/TTF/DejaVuSansMono.ttf",
    "fonts/truetype/liberation/LiberationMono-Regular.ttf",
    "fonts/liberation-mono-fonts/LiberationMono-Regular.ttf",
    "fonts/liberation/LiberationMono-Regular.ttf",
];

/// The value of `XDG_DATA_DIRS` when it is unset or empty, as the XDG Base
/// Directory specification says.
const XDG_DATA_DIRS_DEFAULT: &str = "/usr/local/share/:/usr/share/";

/// The first font file of the candidates that can be read, with its path.
pub(crate) fn load_monospace_font() -> Option<(PathBuf, Vec<u8>)> {
    let candidates = if cfg!(windows) {
        windows_candidates(env::var_os("WINDIR"))
    } else if cfg!(target_os = "android") {
        vec![PathBuf::from(ANDROID_FONT)]
    } else {
        xdg_candidates(env::var_os("XDG_DATA_DIRS"))
    };
    candidates
        .into_iter()
        .find_map(|path| read_font(&path).map(|bytes| (path, bytes)))
}

fn read_font(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_FONT_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_FONT_BYTES && !bytes.is_empty()).then_some(bytes)
}

fn windows_candidates(windir: Option<OsString>) -> Vec<PathBuf> {
    let Some(windir) = windir.filter(|dir| !dir.is_empty()) else {
        return Vec::new();
    };
    let fonts = PathBuf::from(windir).join("Fonts");
    WINDOWS_FONTS.iter().map(|name| fonts.join(name)).collect()
}

fn xdg_candidates(data_dirs: Option<OsString>) -> Vec<PathBuf> {
    let data_dirs = data_dirs
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| OsString::from(XDG_DATA_DIRS_DEFAULT));
    let data_dirs = data_dirs.to_string_lossy().into_owned();
    data_dirs
        .split(':')
        .filter(|dir| !dir.is_empty())
        .flat_map(|dir| XDG_FONTS.iter().map(move |font| Path::new(dir).join(font)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_fonts_are_looked_for_under_windir() {
        let windir = PathBuf::from("windows-folder");

        let candidates = windows_candidates(Some(windir.clone().into_os_string()));

        assert_eq!(
            candidates,
            [
                windir.join("Fonts").join("consola.ttf"),
                windir.join("Fonts").join("lucon.ttf"),
                windir.join("Fonts").join("cour.ttf"),
            ]
        );
    }

    #[test]
    fn without_windir_no_windows_font_is_looked_for() {
        assert!(windows_candidates(None).is_empty());
        assert!(windows_candidates(Some(OsString::new())).is_empty());
    }

    #[test]
    fn each_xdg_data_folder_is_searched_in_order() {
        let candidates = xdg_candidates(Some(OsString::from("first:second")));

        assert_eq!(candidates.len(), 2 * XDG_FONTS.len());
        assert_eq!(candidates[0], Path::new("first").join(XDG_FONTS[0]));
        assert_eq!(
            candidates[XDG_FONTS.len()],
            Path::new("second").join(XDG_FONTS[0])
        );
    }

    #[test]
    fn an_unset_or_empty_xdg_variable_means_the_default_folders() {
        for unset in [None, Some(OsString::new())] {
            let candidates = xdg_candidates(unset);

            assert_eq!(
                candidates[0],
                Path::new("/usr/local/share/").join(XDG_FONTS[0])
            );
            assert_eq!(
                candidates[XDG_FONTS.len()],
                Path::new("/usr/share/").join(XDG_FONTS[0])
            );
        }
    }

    #[test]
    fn a_missing_file_is_not_a_font() {
        assert_eq!(read_font(Path::new("no-such-font.ttf")), None);
    }
}
