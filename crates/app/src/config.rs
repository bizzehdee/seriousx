//! The user's `seriousx.toml` configuration file.

use std::{
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use serde::Deserialize;
use seriousx_auth::ClientId;

use crate::user_dirs::user_config_dir;

const APP_DIR: &str = "seriousx";
const FILE_NAME: &str = "seriousx.toml";
const MAX_FILE_BYTES: u64 = 64 * 1024;
/// The longest controller name that `input_device` takes, in bytes.
const MAX_INPUT_DEVICE_BYTES: usize = 256;

/// The client ID that sign-in uses when the configuration names none.
///
/// It is the client ID that the reference project `xal-node` signs in with
/// (see `NOTICE`). The owner decided on 2026-12-10 to build it in. This is
/// the one place that holds it: when Microsoft blocks it (risk K1),
/// `client_id` in the configuration file replaces it without a new build.
const DEFAULT_CLIENT_ID: &str = "1f907974-e22b-4810-a9de-d9647380c97e";

/// The content of the configuration file. Every part is optional.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The `[auth]` table.
    #[serde(default)]
    pub auth: AuthSection,
    /// The `[input]` table.
    #[serde(default)]
    pub input: InputSection,
}

/// The `[input]` table of the configuration file.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct InputSection {
    /// The controller to follow, by name. Without it, the first controller.
    #[serde(default)]
    pub input_device: Option<InputDeviceName>,
}

/// The name of a controller, as `seriousx controllers` prints it.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(try_from = "String")]
pub struct InputDeviceName(String);

/// Why a controller name was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum InputDeviceNameError {
    #[error("the controller name is empty")]
    Empty,
    #[error("the controller name is longer than {MAX_INPUT_DEVICE_BYTES} bytes")]
    TooLong,
}

impl InputDeviceName {
    pub fn new(name: impl Into<String>) -> Result<Self, InputDeviceNameError> {
        let name = name.into();
        if name.is_empty() {
            Err(InputDeviceNameError::Empty)
        } else if name.len() > MAX_INPUT_DEVICE_BYTES {
            Err(InputDeviceNameError::TooLong)
        } else {
            Ok(Self(name))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl TryFrom<String> for InputDeviceName {
    type Error = InputDeviceNameError;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

/// The `[auth]` table of the configuration file.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AuthSection {
    /// The OAuth client ID that sign-in uses.
    #[serde(default = "default_client_id")]
    pub client_id: ClientId,
}

impl Default for AuthSection {
    fn default() -> Self {
        Self {
            client_id: default_client_id(),
        }
    }
}

fn default_client_id() -> ClientId {
    ClientId::new(DEFAULT_CLIENT_ID).expect("a test checks that the built-in client ID is valid")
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

/// Loads the configuration file at its default location. Returns the
/// defaults when the file does not exist, or when the environment names
/// no configuration directory.
pub fn load_default() -> Result<Config, ConfigError> {
    match default_path() {
        Ok(path) => load_or_default(&path),
        Err(ConfigError::NoConfigDir) => Ok(Config::default()),
        Err(error) => Err(error),
    }
}

/// A file that exists and is not valid stays an error: the defaults must
/// not hide a mistake in it.
fn load_or_default(path: &Path) -> Result<Config, ConfigError> {
    match load(path) {
        Err(ConfigError::NotFound { .. }) => Ok(Config::default()),
        result => result,
    }
}

/// Loads and validates the configuration file at `path`. The file must exist.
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
    fn a_file_without_a_client_id_gives_the_built_in_one() {
        let dir = TempDir::new("no-client-id");
        for content in ["", "# a comment only\n", "[auth]\n"] {
            let path = dir.file_with(content);

            let config = load(&path).unwrap();

            assert_eq!(config, Config::default(), "{content:?}");
            assert_eq!(config.auth.client_id.as_str(), DEFAULT_CLIENT_ID);
        }
    }

    #[test]
    fn loads_the_input_device() {
        let dir = TempDir::new("input-device");
        let path = dir.file_with("[input]\ninput_device = \"Generic X-Box pad\"\n");

        let config = load(&path).unwrap();

        assert_eq!(
            config
                .input
                .input_device
                .as_ref()
                .map(InputDeviceName::as_str),
            Some("Generic X-Box pad")
        );
    }

    #[test]
    fn a_file_without_an_input_table_names_no_input_device() {
        let dir = TempDir::new("no-input");
        for content in ["", "[input]\n"] {
            let path = dir.file_with(content);

            assert_eq!(load(&path).unwrap().input.input_device, None, "{content:?}");
        }
    }

    #[test]
    fn an_empty_or_too_long_input_device_is_refused() {
        let dir = TempDir::new("bad-input-device");
        let too_long = "x".repeat(MAX_INPUT_DEVICE_BYTES + 1);
        for name in ["", too_long.as_str()] {
            let path = dir.file_with(&format!("[input]\ninput_device = \"{name}\"\n"));

            let error = load(&path).unwrap_err();

            assert!(matches!(error, ConfigError::Invalid { .. }), "{error:?}");
        }
    }

    #[test]
    fn an_input_device_of_the_longest_length_is_taken() {
        let longest = "x".repeat(MAX_INPUT_DEVICE_BYTES);

        assert_eq!(
            InputDeviceName::new(longest.clone()).unwrap().as_str(),
            longest
        );
    }

    #[test]
    fn an_unknown_key_in_the_input_table_is_refused() {
        let dir = TempDir::new("unknown-input-key");
        let path = dir.file_with("[input]\ndevice = \"Generic X-Box pad\"\n");

        let error = load(&path).unwrap_err();

        assert!(matches!(error, ConfigError::Invalid { .. }), "{error:?}");
    }

    #[test]
    fn a_missing_file_at_the_default_location_gives_the_defaults() {
        let dir = TempDir::new("missing-default");

        let config = load_or_default(&dir.0.join(FILE_NAME)).unwrap();

        assert_eq!(config, Config::default());
    }

    #[test]
    fn an_invalid_file_at_the_default_location_is_still_an_error() {
        let dir = TempDir::new("invalid-default");
        let path = dir.file_with("[auth]\nclient_id = \"has space\"\n");

        let error = load_or_default(&path).unwrap_err();

        assert!(matches!(error, ConfigError::Invalid { .. }), "{error:?}");
    }

    #[test]
    fn the_built_in_client_id_is_valid_and_is_the_one_of_the_reference() {
        // The archived source of the reference project, so that the value
        // is not taken from memory and an edit of it is seen.
        const REFERENCE_SOURCE: &str =
            include_str!("../../../research/sources/xal-node-c59ae43b/src/msal.ts");

        assert!(ClientId::new(DEFAULT_CLIENT_ID).is_ok());
        assert!(REFERENCE_SOURCE.contains(&format!("_clientId = '{DEFAULT_CLIENT_ID}'")));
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
            "[auth]\nclient_id = \"\"\n",
            "[unknown_table]\n",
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
