//! The user's `seriousx.toml` configuration file.

use std::{
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use serde::Deserialize;
use seriousx_auth::ClientId;

use crate::config_dir::user_config_dir;

const APP_DIR: &str = "seriousx";
const FILE_NAME: &str = "seriousx.toml";
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// The content of the configuration file.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The `[auth]` table.
    pub auth: AuthSection,
}

/// The `[auth]` table of the configuration file.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AuthSection {
    /// The OAuth client ID that sign-in uses. The repository holds no default.
    pub client_id: ClientId,
}

/// The configuration file could not be located or loaded.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The environment names no configuration directory.
    #[error("no configuration directory is known for this user")]
    NoConfigDir,
    /// The file does not exist.
    #[error("the configuration file {} does not exist", .path.display())]
    NotFound {
        /// The path that was tried.
        path: PathBuf,
    },
    /// The file exists but could not be read as UTF-8 text.
    #[error("the configuration file {} cannot be read", .path.display())]
    Read {
        /// The path that was tried.
        path: PathBuf,
        /// The underlying failure.
        #[source]
        source: io::Error,
    },
    /// The file is larger than the limit.
    #[error("the configuration file {} is larger than {} bytes", .path.display(), MAX_FILE_BYTES)]
    TooLarge {
        /// The path that was tried.
        path: PathBuf,
    },
    /// The file is not valid TOML, or a key or value is not accepted.
    #[error("the configuration file {} is not valid", .path.display())]
    Invalid {
        /// The path that was tried.
        path: PathBuf,
        /// The parser's description of the problem.
        #[source]
        source: toml::de::Error,
    },
}

/// Returns the default location of the configuration file.
pub fn default_path() -> Result<PathBuf, ConfigError> {
    user_config_dir(|name| env::var_os(name))
        .map(|dir| dir.join(APP_DIR).join(FILE_NAME))
        .ok_or(ConfigError::NoConfigDir)
}

/// Loads and validates the configuration file at `path`.
pub fn load(path: &Path) -> Result<Config, ConfigError> {
    let read_error = |source: io::Error| match source.kind() {
        io::ErrorKind::NotFound => ConfigError::NotFound {
            path: path.to_owned(),
        },
        _ => ConfigError::Read {
            path: path.to_owned(),
            source,
        },
    };

    let file = fs::File::open(path).map_err(read_error)?;
    let mut text = String::new();
    // One byte past the limit is enough to tell that the file is too large
    // without reading all of it.
    file.take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(read_error)?;
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(ConfigError::TooLarge {
            path: path.to_owned(),
        });
    }

    toml::from_str(&text).map_err(|source| ConfigError::Invalid {
        path: path.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory under the system temporary directory, removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(test_name: &str) -> Self {
            let dir = env::temp_dir().join(format!(
                "seriousx-config-test-{}-{test_name}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file_with(&self, content: &str) -> PathBuf {
            let path = self.0.join(FILE_NAME);
            fs::write(&path, content).unwrap();
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            // A failed clean-up must not hide the test's own result.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn loads_the_client_id() {
        let dir = TempDir::new("loads");
        let path = dir.file_with("[auth]\nclient_id = \"0000-test-client\"\n");

        let config = load(&path).unwrap();

        assert_eq!(config.auth.client_id.as_str(), "0000-test-client");
    }

    #[test]
    fn a_missing_file_is_reported_with_its_path() {
        let dir = TempDir::new("missing");
        let path = dir.0.join(FILE_NAME);

        let error = load(&path).unwrap_err();

        assert!(matches!(error, ConfigError::NotFound { path: reported } if reported == path));
    }

    #[test]
    fn invalid_content_is_rejected() {
        let dir = TempDir::new("invalid");
        for content in [
            "[auth]\nclient_id = \"0000-test\"\nunknown_key = 1\n",
            "[auth]\n",
            "[auth]\nclient_id = \"has space\"\n",
            "not toml at all =",
        ] {
            let path = dir.file_with(content);

            let error = load(&path).unwrap_err();

            assert!(
                matches!(error, ConfigError::Invalid { .. }),
                "{content:?} gave {error:?}"
            );
        }
    }

    #[test]
    fn a_file_over_the_limit_is_rejected() {
        let dir = TempDir::new("too-large");
        let padding = "#".repeat(MAX_FILE_BYTES as usize);
        let path = dir.file_with(&format!("{padding}\n[auth]\nclient_id = \"0000-test\"\n"));

        let error = load(&path).unwrap_err();

        assert!(matches!(error, ConfigError::TooLarge { .. }));
    }

    #[test]
    fn the_default_path_ends_with_the_app_directory_and_file_name() {
        // The test environment of every supported platform names a
        // configuration directory, so only the tail is asserted.
        if let Ok(path) = default_path() {
            assert!(path.ends_with(Path::new(APP_DIR).join(FILE_NAME)));
        }
    }
}
