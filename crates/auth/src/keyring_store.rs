//! The refresh token in the operating system's credential store.

use std::{collections::HashMap, sync::Arc};

use keyring_core::{Entry, Error as KeyringError};

use crate::{
    credential_store::{CredentialStore, StoreError},
    secret::Secret,
};

const SERVICE_NAME: &str = "seriousx";
const ACCOUNT_NAME: &str = "microsoft-refresh-token";

/// Stores the refresh token in Windows Credential Manager or in the Linux
/// Secret Service.
pub struct KeyringStore {
    entry: Entry,
}

impl KeyringStore {
    /// Connects to the credential store of the operating system.
    ///
    /// Returns [`StoreError::Unavailable`] when the system has none, so
    /// that the caller can choose another store.
    pub fn open() -> Result<Self, StoreError> {
        Self::open_named(SERVICE_NAME, ACCOUNT_NAME)
    }

    fn open_named(service: &str, account: &str) -> Result<Self, StoreError> {
        let store = platform_store()?;
        let entry =
            Entry::new_in_store_with_modifiers(&store, service, account, &entry_modifiers())
                .map_err(map_error)?;
        Ok(Self { entry })
    }
}

impl CredentialStore for KeyringStore {
    fn save(&self, refresh_token: &Secret) -> Result<(), StoreError> {
        // Bytes, not a password string: the Windows store encodes a string
        // as UTF-16, which halves the length it can hold.
        self.entry
            .set_secret(refresh_token.expose().as_bytes())
            .map_err(map_error)
    }

    fn load(&self) -> Result<Option<Secret>, StoreError> {
        let bytes = match self.entry.get_secret() {
            Ok(bytes) => bytes,
            Err(KeyringError::NoEntry) => return Ok(None),
            Err(error) => return Err(map_error(error)),
        };
        String::from_utf8(bytes)
            .ok()
            .and_then(|value| Secret::new(value).ok())
            .map(Some)
            .ok_or(StoreError::InvalidStoredValue)
    }

    fn delete(&self) -> Result<(), StoreError> {
        match self.entry.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(error) => Err(map_error(error)),
        }
    }
}

#[cfg(windows)]
fn platform_store() -> Result<Arc<keyring_core::CredentialStore>, StoreError> {
    let store = windows_native_keyring_store::Store::new().map_err(unavailable)?;
    Ok(store)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_store() -> Result<Arc<keyring_core::CredentialStore>, StoreError> {
    let store = zbus_secret_service_keyring_store::Store::new().map_err(unavailable)?;
    Ok(store)
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
fn platform_store() -> Result<Arc<keyring_core::CredentialStore>, StoreError> {
    Err(StoreError::Unavailable { source: None })
}

fn entry_modifiers() -> HashMap<&'static str, &'static str> {
    if cfg!(windows) {
        // The store's default is "Enterprise", which copies the credential
        // to other machines with a roaming profile. The refresh token must
        // stay on the machine where the user signed in.
        HashMap::from([("persistence", "Local")])
    } else {
        HashMap::new()
    }
}

/// A failure to reach the store at all, whatever its kind.
#[cfg(any(windows, all(unix, not(target_os = "macos"))))]
fn unavailable(error: KeyringError) -> StoreError {
    match error {
        KeyringError::PlatformFailure(source) | KeyringError::NoStorageAccess(source) => {
            StoreError::Unavailable {
                source: Some(source),
            }
        }
        _ => StoreError::Unavailable { source: None },
    }
}

/// Converts a store error, and drops every payload that can hold a stored
/// value: `BadEncoding` and `BadDataFormat` carry the stored bytes, and
/// `Ambiguous` carries the matching entries.
fn map_error(error: KeyringError) -> StoreError {
    let condition = match error {
        KeyringError::NoStorageAccess(source) => {
            return StoreError::Unavailable {
                source: Some(source),
            };
        }
        KeyringError::PlatformFailure(source) => return StoreError::Failed { source },
        KeyringError::TooLong(..) => return StoreError::TooLong,
        KeyringError::BadEncoding(_) | KeyringError::BadDataFormat(..) => {
            return StoreError::InvalidStoredValue;
        }
        KeyringError::NoEntry => "no entry",
        KeyringError::BadStoreFormat(_) => "the store data is malformed",
        KeyringError::Invalid(..) => "a parameter was rejected",
        KeyringError::Ambiguous(_) => "more than one credential matches",
        KeyringError::NoDefaultStore => "no default store",
        KeyringError::NotSupportedByStore(_) => "the operation is not supported",
        _ => "unknown",
    };
    StoreError::Unexpected { condition }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_TOKEN: &str = "fake-refresh-token-one";
    const SECOND_TOKEN: &str = "fake-refresh-token-two";

    fn secret(value: &str) -> Secret {
        Secret::new(value.to_owned()).unwrap()
    }

    /// Opens a store under a name that no real credential has, and deletes
    /// the credential when the test ends. `None` means the platform has no
    /// store, which is a failure on Windows.
    struct TestStore(KeyringStore);

    impl TestStore {
        fn open(test_name: &str) -> Option<Self> {
            let service = format!("seriousx-test-{}-{test_name}", std::process::id());
            match KeyringStore::open_named(&service, ACCOUNT_NAME) {
                Ok(store) => Some(Self(store)),
                Err(StoreError::Unavailable { .. }) if !cfg!(windows) => None,
                Err(error) => panic!("the store could not be opened: {error:?}"),
            }
        }
    }

    impl Drop for TestStore {
        fn drop(&mut self) {
            // A failed clean-up must not hide the test's own result.
            let _ = self.0.delete();
        }
    }

    #[test]
    fn saves_loads_replaces_and_deletes() {
        let Some(TestStore(ref store)) = TestStore::open("round-trip") else {
            return;
        };

        assert!(store.load().unwrap().is_none());

        store.save(&secret(FIRST_TOKEN)).unwrap();
        assert_eq!(store.load().unwrap().unwrap().expose(), FIRST_TOKEN);

        store.save(&secret(SECOND_TOKEN)).unwrap();
        assert_eq!(store.load().unwrap().unwrap().expose(), SECOND_TOKEN);

        store.delete().unwrap();
        assert!(store.load().unwrap().is_none());
        store.delete().unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn the_windows_credential_stays_on_the_machine() {
        let test_store = TestStore::open("persistence").unwrap();
        let store = &test_store.0;
        store.save(&secret(FIRST_TOKEN)).unwrap();

        let attributes = store.entry.get_attributes().unwrap();

        assert_eq!(attributes["persistence"].to_ascii_lowercase(), "local");
    }

    #[cfg(windows)]
    #[test]
    fn a_token_over_the_windows_limit_is_rejected_without_showing_it() {
        const WINDOWS_LIMIT_BYTES: usize = 2560;
        let test_store = TestStore::open("too-long").unwrap();
        let token = "t".repeat(WINDOWS_LIMIT_BYTES + 1);

        let error = test_store.0.save(&secret(&token)).unwrap_err();

        assert!(matches!(error, StoreError::TooLong), "{error:?}");
        assert!(!format!("{error} {error:?}").contains("ttt"));
    }

    #[test]
    fn the_error_mapping_drops_stored_bytes() {
        for error in [
            KeyringError::BadEncoding(FIRST_TOKEN.as_bytes().to_vec()),
            KeyringError::BadDataFormat(
                FIRST_TOKEN.as_bytes().to_vec(),
                Box::new(std::io::Error::other("a platform error")),
            ),
        ] {
            let mapped = map_error(error);

            assert!(matches!(mapped, StoreError::InvalidStoredValue));
            assert!(!format!("{mapped} {mapped:?}").contains(FIRST_TOKEN));
        }
    }
}
