//! The refresh token in the operating system's credential store.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use keyring_core::{Entry, Error as KeyringError};

use crate::{
    credential_store::{CredentialStore, StoreError},
    secret::Secret,
};

const SERVICE_NAME: &str = "seriousx";
const ACCOUNT_NAME: &str = "microsoft-refresh-token";
/// How long after a save "no entry" is doubted. Windows was seen to report
/// it for a credential that it had just stored (#164).
const DOUBT: Duration = Duration::from_secs(2);
/// How long to wait before asking again.
const PAUSE: Duration = Duration::from_millis(20);

/// Stores the refresh token in Windows Credential Manager, in the Linux
/// Secret Service, or with a key of the Android Keystore.
pub struct KeyringStore {
    entry: Entry,
    /// Until when "no entry" is doubted, as this run has just saved.
    doubted_until: Mutex<Option<Instant>>,
}

impl KeyringStore {
    /// Connects to the credential store of the operating system.
    ///
    /// Returns [`StoreError::Unavailable`] when the system has none, so
    /// that the caller can choose another store.
    pub fn open() -> Result<Self, StoreError> {
        Self::open_named(SERVICE_NAME, ACCOUNT_NAME)
    }

    /// The same for the sign-in `id`, one of several (#286). `id` names the
    /// entry, so it must say nothing about the user.
    pub fn open_for(id: &str) -> Result<Self, StoreError> {
        Self::open_named(SERVICE_NAME, &format!("{ACCOUNT_NAME}-{id}"))
    }

    fn open_named(service: &str, account: &str) -> Result<Self, StoreError> {
        let store = platform_store()?;
        let entry =
            Entry::new_in_store_with_modifiers(&store, service, account, &entry_modifiers())
                .map_err(map_error)?;
        Ok(Self {
            entry,
            doubted_until: Mutex::new(None),
        })
    }

    fn doubted_until(&self) -> MutexGuard<'_, Option<Instant>> {
        // A time is whole whatever a thread that panicked was doing.
        let time = self.doubted_until.lock();
        time.unwrap_or_else(PoisonError::into_inner)
    }
}

/// Does `ask`, and does it again while it finds no entry before `until`.
fn ask_until<T>(
    until: Option<Instant>,
    mut ask: impl FnMut() -> Result<T, KeyringError>,
) -> Result<T, KeyringError> {
    loop {
        match ask() {
            Err(KeyringError::NoEntry) if until.is_some_and(|until| Instant::now() < until) => {
                thread::sleep(PAUSE);
            }
            answer => return answer,
        }
    }
}

/// Deletes with `delete`. Finding nothing is a success, except when a value
/// was saved so shortly before that it must be there.
fn delete_until(
    until: Option<Instant>,
    delete: impl FnMut() -> Result<(), KeyringError>,
) -> Result<(), StoreError> {
    let doubted = until.is_some_and(|until| Instant::now() < until);
    match ask_until(until, delete) {
        Err(KeyringError::NoEntry) if doubted => Err(StoreError::Unexpected {
            condition: "a credential just saved was not found",
        }),
        Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
        Err(error) => Err(map_error(error)),
    }
}

impl CredentialStore for KeyringStore {
    fn save(&self, refresh_token: &Secret) -> Result<(), StoreError> {
        // Bytes, not a password string: the Windows store encodes a string
        // as UTF-16, which halves the length it can hold.
        self.entry
            .set_secret(refresh_token.expose().as_bytes())
            .map_err(map_error)?;
        if cfg!(windows) {
            *self.doubted_until() = Some(Instant::now() + DOUBT);
        }
        Ok(())
    }

    fn load(&self) -> Result<Option<Secret>, StoreError> {
        let until = *self.doubted_until();
        let bytes = match ask_until(until, || self.entry.get_secret()) {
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
        let until = *self.doubted_until();
        delete_until(until, || self.entry.delete_credential())?;
        *self.doubted_until() = None;
        Ok(())
    }
}

#[cfg(windows)]
fn platform_store() -> Result<Arc<keyring_core::CredentialStore>, StoreError> {
    let store = windows_native_keyring_store::Store::new().map_err(unavailable)?;
    Ok(store)
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn platform_store() -> Result<Arc<keyring_core::CredentialStore>, StoreError> {
    let store = zbus_secret_service_keyring_store::Store::new().map_err(unavailable)?;
    Ok(store)
}

/// Encrypted with a key that the phone's Keystore holds, in the app's own
/// storage (#267).
#[cfg(target_os = "android")]
fn platform_store() -> Result<Arc<keyring_core::CredentialStore>, StoreError> {
    let store = android_native_keyring_store::Store::new().map_err(unavailable)?;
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

    #[test]
    fn two_sign_ins_are_kept_apart() {
        let service = format!("seriousx-test-{}-apart", std::process::id());
        let open = |account| match KeyringStore::open_named(&service, account) {
            Ok(store) => Some(TestStore(store)),
            Err(StoreError::Unavailable { .. }) if !cfg!(windows) => None,
            Err(error) => panic!("the store could not be opened: {error:?}"),
        };
        let (Some(one), Some(two)) = (open("token"), open("token-2")) else {
            return;
        };
        one.0.save(&secret(FIRST_TOKEN)).unwrap();
        two.0.save(&secret(SECOND_TOKEN)).unwrap();

        two.0.delete().unwrap();

        assert_eq!(one.0.load().unwrap().unwrap().expose(), FIRST_TOKEN);
        assert!(two.0.load().unwrap().is_none());
    }

    #[cfg(windows)]
    #[test]
    fn the_windows_credential_stays_on_the_machine() {
        let test_store = TestStore::open("persistence").unwrap();
        let store = &test_store.0;
        store.save(&secret(FIRST_TOKEN)).unwrap();

        assert!(store.load().unwrap().is_some());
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

    /// Finds no entry for the first `times` times.
    fn late(times: usize) -> impl FnMut() -> Result<(), KeyringError> {
        let mut left = times;
        move || {
            if left == 0 {
                return Ok(());
            }
            left -= 1;
            Err(KeyringError::NoEntry)
        }
    }

    #[test]
    fn a_value_that_shows_late_is_found_only_shortly_after_a_save() {
        let soon = || Some(Instant::now() + Duration::from_secs(30));
        assert!(ask_until(soon(), late(3)).is_ok());
        assert!(delete_until(soon(), late(3)).is_ok());

        // Without a save, or long after it, the first answer is believed.
        for until in [None, Some(Instant::now())] {
            let answer = ask_until(until, late(1));
            assert!(matches!(answer, Err(KeyringError::NoEntry)));
            assert!(delete_until(until, late(1)).is_ok());
        }
    }

    #[test]
    fn a_value_just_saved_that_cannot_be_deleted_is_an_error() {
        let until = Some(Instant::now() + PAUSE * 3);
        let error = delete_until(until, late(usize::MAX)).unwrap_err();
        assert!(matches!(error, StoreError::Unexpected { .. }), "{error:?}");
    }

    #[test]
    fn another_failure_is_not_asked_again() {
        let mut asked = 0;
        let until = Some(Instant::now() + Duration::from_secs(30));
        let answer = ask_until::<()>(until, || {
            asked += 1;
            Err(KeyringError::NoDefaultStore)
        });
        assert!(answer.is_err());
        assert_eq!(asked, 1);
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
