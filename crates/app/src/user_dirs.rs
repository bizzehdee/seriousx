//! The per-user directories of the operating system.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

/// The variable `name` of the environment. An Android app has none of those
/// that name a folder, so there they come from the app's own folders (#267).
pub(crate) fn environment(name: &str) -> Option<OsString> {
    #[cfg(target_os = "android")]
    {
        let place = seriousx_android_host::place();
        match name {
            "HOME" => Some(place.files),
            VIDEOS_FOLDER => place.videos,
            PICTURES_FOLDER => place.pictures,
            _ => None,
        }
        .map(PathBuf::into_os_string)
    }
    #[cfg(not(target_os = "android"))]
    std::env::var_os(name)
}

/// The names of the folders for videos and pictures in [`environment`] on
/// Android. In a desktop's `user-dirs.dirs` they are keys, not variables.
const VIDEOS_FOLDER: &str = "XDG_VIDEOS_DIR";
const PICTURES_FOLDER: &str = "XDG_PICTURES_DIR";

/// Returns the user's configuration directory, or `None` when the
/// environment does not name one.
///
/// The environment lookup is injected so that tests do not depend on the
/// machine they run on.
pub fn user_config_dir(get_env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |name: &str| absolute_path(&get_env, name);

    if cfg!(windows) {
        absolute("APPDATA")
    } else {
        // The XDG Base Directory Specification says a relative
        // XDG_CONFIG_HOME is invalid and must be ignored.
        absolute("XDG_CONFIG_HOME").or_else(|| absolute("HOME").map(|home| home.join(".config")))
    }
}

/// Returns the user's data directory, or `None` when the environment does
/// not name one. Unix only: the one use is the token file, which Windows
/// does not have.
#[cfg(unix)]
pub fn user_data_dir(get_env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    // The XDG Base Directory Specification: a relative XDG_DATA_HOME is
    // invalid, and the default is `$HOME/.local/share`.
    absolute_path(&get_env, "XDG_DATA_HOME")
        .or_else(|| absolute_path(&get_env, "HOME").map(|home| home.join(".local").join("share")))
}

/// Returns the user's state directory, for what the client remembers
/// between runs, or `None` when the environment does not name one.
///
/// On Unix, `XDG_STATE_HOME`, else `$HOME/.local/state`, as the XDG Base
/// Directory Specification says; on Windows, `%LOCALAPPDATA%`.
pub fn user_state_dir(get_env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if cfg!(windows) {
        absolute_path(&get_env, "LOCALAPPDATA")
    } else {
        // A relative XDG_STATE_HOME is invalid and must be ignored.
        absolute_path(&get_env, "XDG_STATE_HOME").or_else(|| {
            absolute_path(&get_env, "HOME").map(|home| home.join(".local").join("state"))
        })
    }
}

/// Returns the folder for the user's videos, or the home folder when that
/// does not exist, or `None` when the environment names no home.
///
/// On Unix, the folder is `XDG_VIDEOS_DIR` in `user-dirs.dirs` of the
/// configuration directory, or else `$HOME/Videos`; on Windows,
/// `%USERPROFILE%\Videos`. The environment, the reading of a file and the
/// test for a folder are injected so that tests do not depend on the
/// machine they run on.
pub fn user_videos_dir(
    get_env: impl Fn(&str) -> Option<OsString>,
    read: impl Fn(&Path) -> Option<String>,
    is_dir: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    user_media_dir(Media::Videos, get_env, read, is_dir)
}

/// Returns the folder for the user's pictures, as [`user_videos_dir`] does
/// for videos: `XDG_PICTURES_DIR` or `$HOME/Pictures` on Unix,
/// `%USERPROFILE%\Pictures` on Windows, else home (#208).
pub fn user_pictures_dir(
    get_env: impl Fn(&str) -> Option<OsString>,
    read: impl Fn(&Path) -> Option<String>,
    is_dir: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    user_media_dir(Media::Pictures, get_env, read, is_dir)
}

/// A folder of the user's media that `user-dirs.dirs` names.
#[derive(Debug, Clone, Copy)]
enum Media {
    Videos,
    Pictures,
}

impl Media {
    /// Its key in `user-dirs.dirs`, with the `=`.
    fn key(self) -> &'static str {
        match self {
            Self::Videos => "XDG_VIDEOS_DIR=",
            Self::Pictures => "XDG_PICTURES_DIR=",
        }
    }

    /// Its name in the home folder when `user-dirs.dirs` names none.
    fn folder(self) -> &'static str {
        match self {
            Self::Videos => "Videos",
            Self::Pictures => "Pictures",
        }
    }
}

fn user_media_dir(
    media: Media,
    get_env: impl Fn(&str) -> Option<OsString>,
    read: impl Fn(&Path) -> Option<String>,
    is_dir: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    if cfg!(target_os = "android") {
        return absolute_path(
            &get_env,
            match media {
                Media::Videos => VIDEOS_FOLDER,
                Media::Pictures => PICTURES_FOLDER,
            },
        );
    }
    let home = absolute_path(&get_env, if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    let named = if cfg!(windows) {
        None
    } else {
        user_config_dir(&get_env)
            .and_then(|config| read(&config.join("user-dirs.dirs")))
            .and_then(|text| xdg_media_dir(&text, media, &home))
    };
    let folder = named.unwrap_or_else(|| home.join(media.folder()));
    Some(if is_dir(&folder) { folder } else { home })
}

/// The folder of `media` in a `user-dirs.dirs` file, whose values have the
/// form `"$HOME/<path>"` or `"/<path>"`, as `xdg-user-dirs` writes them.
fn xdg_media_dir(text: &str, media: Media, home: &Path) -> Option<PathBuf> {
    let value = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .find_map(|line| line.strip_prefix(media.key()))?;
    let value = value.strip_prefix('"')?.strip_suffix('"')?;
    if let Some(rest) = value.strip_prefix("$HOME") {
        let rest = rest.trim_start_matches('/');
        // `$HOME/` alone means the folder is not set.
        return (!rest.is_empty()).then(|| home.join(rest));
    }
    Some(PathBuf::from(value)).filter(|path| path.is_absolute())
}

fn absolute_path(get_env: &impl Fn(&str) -> Option<OsString>, name: &str) -> Option<PathBuf> {
    get_env(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        }
    }

    #[test]
    fn no_value_gives_no_directory() {
        assert_eq!(user_config_dir(env(&[])), None);
    }

    #[cfg(windows)]
    #[test]
    fn windows_uses_appdata() {
        let dir = user_config_dir(env(&[("APPDATA", r"C:\Users\test\AppData\Roaming")]));

        assert_eq!(dir, Some(PathBuf::from(r"C:\Users\test\AppData\Roaming")));
    }

    #[cfg(windows)]
    #[test]
    fn windows_ignores_a_relative_value() {
        assert_eq!(
            user_config_dir(env(&[("APPDATA", r"AppData\Roaming")])),
            None
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn xdg_config_home_wins() {
        let dir = user_config_dir(env(&[
            ("XDG_CONFIG_HOME", "/home/test/.xdg"),
            ("HOME", "/home/test"),
        ]));

        assert_eq!(dir, Some(PathBuf::from("/home/test/.xdg")));
    }

    #[cfg(not(windows))]
    #[test]
    fn home_is_the_fallback() {
        let dir = user_config_dir(env(&[("HOME", "/home/test")]));

        assert_eq!(dir, Some(PathBuf::from("/home/test/.config")));
    }

    #[cfg(not(windows))]
    #[test]
    fn a_relative_xdg_config_home_is_ignored() {
        let dir = user_config_dir(env(&[
            ("XDG_CONFIG_HOME", "relative/dir"),
            ("HOME", "/home/test"),
        ]));

        assert_eq!(dir, Some(PathBuf::from("/home/test/.config")));
    }

    #[cfg(unix)]
    #[test]
    fn xdg_data_home_wins() {
        let dir = user_data_dir(env(&[
            ("XDG_DATA_HOME", "/home/test/.xdg-data"),
            ("HOME", "/home/test"),
        ]));

        assert_eq!(dir, Some(PathBuf::from("/home/test/.xdg-data")));
    }

    #[cfg(unix)]
    #[test]
    fn the_data_directory_falls_back_to_home() {
        for pairs in [
            vec![("HOME", "/home/test")],
            vec![("XDG_DATA_HOME", "relative/data"), ("HOME", "/home/test")],
        ] {
            assert_eq!(
                user_data_dir(env(&pairs)),
                Some(PathBuf::from("/home/test/.local/share"))
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn no_home_gives_no_data_directory() {
        assert_eq!(user_data_dir(env(&[("HOME", "relative")])), None);
    }

    #[cfg(unix)]
    #[test]
    fn the_state_directory_is_xdg_state_home_or_under_home() {
        assert_eq!(
            user_state_dir(env(&[("XDG_STATE_HOME", "/state"), ("HOME", "/home/test")])),
            Some(PathBuf::from("/state"))
        );
        assert_eq!(
            user_state_dir(env(&[("XDG_STATE_HOME", "state"), ("HOME", "/home/test")])),
            Some(PathBuf::from("/home/test/.local/state"))
        );
        assert_eq!(user_state_dir(env(&[])), None);
    }

    #[cfg(unix)]
    mod videos {
        use super::*;

        const HOME: &str = "/home/test";

        fn videos(dirs: Option<&str>, existing: &[&str]) -> Option<PathBuf> {
            user_videos_dir(
                env(&[("HOME", HOME)]),
                |path| {
                    (path == Path::new("/home/test/.config/user-dirs.dirs"))
                        .then(|| dirs.map(str::to_owned))
                        .flatten()
                },
                |path| existing.iter().any(|dir| path == Path::new(dir)),
            )
        }

        #[test]
        fn the_folder_named_in_user_dirs_is_used() {
            let dirs = "# written by xdg-user-dirs\nXDG_VIDEOS_DIR=\"$HOME/Films\"\n";

            assert_eq!(
                videos(Some(dirs), &["/home/test/Films"]),
                Some(PathBuf::from("/home/test/Films"))
            );
        }

        #[test]
        fn an_absolute_folder_in_user_dirs_is_used() {
            let dirs = "XDG_VIDEOS_DIR=\"/data/videos\"\n";

            assert_eq!(
                videos(Some(dirs), &["/data/videos"]),
                Some(PathBuf::from("/data/videos"))
            );
        }

        #[test]
        fn without_user_dirs_the_videos_folder_of_home_is_used() {
            assert_eq!(
                videos(None, &["/home/test/Videos"]),
                Some(PathBuf::from("/home/test/Videos"))
            );
        }

        #[test]
        fn a_folder_that_does_not_exist_gives_home() {
            let dirs = "XDG_VIDEOS_DIR=\"$HOME/\"\n";

            assert_eq!(videos(Some(dirs), &[]), Some(PathBuf::from(HOME)));
            assert_eq!(videos(None, &[]), Some(PathBuf::from(HOME)));
        }

        #[test]
        fn no_home_gives_no_folder() {
            assert_eq!(user_videos_dir(env(&[]), |_| None, |_| true), None);
        }
    }

    #[cfg(unix)]
    mod pictures {
        use super::*;

        const HOME: &str = "/home/test";

        fn pictures(dirs: Option<&str>, existing: &[&str]) -> Option<PathBuf> {
            user_pictures_dir(
                env(&[("HOME", HOME)]),
                |path| {
                    (path == Path::new("/home/test/.config/user-dirs.dirs"))
                        .then(|| dirs.map(str::to_owned))
                        .flatten()
                },
                |path| existing.iter().any(|dir| path == Path::new(dir)),
            )
        }

        #[test]
        fn the_pictures_folder_named_in_user_dirs_is_used_not_the_videos() {
            let dirs = "XDG_VIDEOS_DIR=\"$HOME/Films\"\nXDG_PICTURES_DIR=\"$HOME/Photos\"\n";

            assert_eq!(
                pictures(Some(dirs), &["/home/test/Films", "/home/test/Photos"]),
                Some(PathBuf::from("/home/test/Photos"))
            );
        }

        #[test]
        fn without_user_dirs_the_pictures_folder_of_home_is_used() {
            assert_eq!(
                pictures(None, &["/home/test/Pictures"]),
                Some(PathBuf::from("/home/test/Pictures"))
            );
        }

        #[test]
        fn a_pictures_folder_that_does_not_exist_gives_home() {
            assert_eq!(pictures(None, &[]), Some(PathBuf::from(HOME)));
        }
    }
}
