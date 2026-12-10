//! The per-user directories of the operating system.

use std::{ffi::OsString, path::PathBuf};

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
}
