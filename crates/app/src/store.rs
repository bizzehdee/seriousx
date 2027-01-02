//! The choice of the store for the refresh token.
//!
//! The credential store of the system, or on Unix a file when the system
//! has none. This module is the one place that knows the difference.

use std::{
    io::{self, Write},
    path::PathBuf,
};

#[cfg(all(unix, not(target_os = "android")))]
use seriousx_auth::FileStore;
use seriousx_auth::{CredentialStore, KeyringStore, StoreError};
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
use seriousx_auth::{PortalSecret, SealedStore};

use crate::accounts::AccountId;

/// The directory of the token file inside the user's data directory.
#[cfg(all(unix, not(target_os = "android")))]
const APP_DIR: &str = "seriousx";

/// The store that was chosen.
pub struct OpenedStore {
    /// The store to use.
    pub store: Box<dyn CredentialStore>,
    /// The directory of the token file, when the file store was chosen.
    pub file_directory: Option<PathBuf>,
}

impl OpenedStore {
    /// Tells the user when the sign-in is kept in a file, because a file
    /// is protected less well than a credential store.
    pub fn write_notice(&self, out: &mut impl Write) -> io::Result<()> {
        if let Some(directory) = &self.file_directory {
            writeln!(
                out,
                "This system has no credential store. The sign-in is kept in a file in {}. \
                 Only your user can open the file. It is not encrypted.",
                directory.display()
            )?;
        }
        Ok(())
    }
}

/// Opens the entry of `account` in the credential store of the system.
fn open_system(account: &AccountId) -> Result<KeyringStore, StoreError> {
    if account.is_first() {
        KeyringStore::open()
    } else {
        KeyringStore::open_for(account.as_str())
    }
}

/// Opens the credential store of the system for `account`. A phone always has one, so the
/// sign-in is never put in a file there (#267).
#[cfg(any(not(unix), target_os = "android"))]
pub fn open_store_for(account: &AccountId) -> Result<OpenedStore, StoreError> {
    Ok(OpenedStore {
        store: Box::new(open_system(account)?),
        file_directory: None,
    })
}

/// Opens the credential store of the system for `account`, or the file store when the
/// system has none. In a snap, an encrypted file goes first.
#[cfg(all(unix, not(target_os = "android")))]
pub fn open_store_for(account: &AccountId) -> Result<OpenedStore, StoreError> {
    let directory = crate::user_dirs::user_data_dir(crate::user_dirs::environment)
        .map(|data_dir| data_dir.join(APP_DIR));
    let file = |directory| {
        if account.is_first() {
            FileStore::new(directory)
        } else {
            FileStore::new_for(directory, account.as_str())
        }
    };
    #[cfg(not(target_os = "macos"))]
    if in_snap(crate::user_dirs::environment) {
        let id = (!account.is_first()).then_some(account.as_str());
        let secret = PortalSecret::from_portal();
        if let Some(opened) = choose_in_snap(secret, directory.as_deref(), id, file)? {
            return Ok(opened);
        }
    }
    choose(open_system(account), directory, file)
}

/// Whether the client runs in its own snap, and not only in the terminal of
/// another one.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub(crate) fn in_snap(get_env: impl Fn(&str) -> Option<std::ffi::OsString>) -> bool {
    get_env("SNAP_NAME").is_some_and(|name| name == APP_DIR)
}

/// The encrypted file in `directory`, with the `secret` that the desktop
/// gave (#297); none when the desktop has no such secret. A sign-in that is
/// in the file that is not encrypted is moved. The keyring is left alone: its
/// entry can be that of a client outside the snap.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn choose_in_snap(
    secret: Result<PortalSecret, StoreError>,
    directory: Option<&std::path::Path>,
    id: Option<&str>,
    file: impl Fn(PathBuf) -> FileStore,
) -> Result<Option<OpenedStore>, StoreError> {
    let secret = match secret {
        Ok(secret) => secret,
        Err(StoreError::Unavailable { .. }) => {
            tracing::warn!("the desktop has no secret for the snap");
            return Ok(None);
        }
        // A desktop that has one and fails is not replaced by a weaker store.
        Err(error) => return Err(error),
    };
    let Some(directory) = directory else {
        return Err(StoreError::Unavailable { source: None });
    };
    let sealed = SealedStore::new(directory.to_owned(), id, &secret)?;
    let plain = file(directory.to_owned());
    // It is the newer one: it is only there when the last run had no secret.
    if let Some(token) = plain.load()? {
        sealed.save(&token)?;
        // Read back first, so that a failure loses nothing.
        let kept = sealed.load()?;
        if kept.is_none_or(|kept| kept.expose() != token.expose()) {
            return Err(StoreError::Unexpected {
                condition: "the encrypted sign-in could not be read back",
            });
        }
        plain.delete()?;
    }
    Ok(Some(OpenedStore {
        store: Box::new(sealed),
        file_directory: None,
    }))
}

/// `system` is the result of opening the system's store. A parameter so
/// that a test needs no Secret Service. `file` gives the account's file
/// store in a directory.
#[cfg(all(unix, not(target_os = "android")))]
fn choose<S: CredentialStore + 'static>(
    system: Result<S, StoreError>,
    file_directory: Option<PathBuf>,
    file: impl Fn(PathBuf) -> FileStore,
) -> Result<OpenedStore, StoreError> {
    match system {
        Ok(store) => {
            if let Some(directory) = file_directory {
                // A token file of an earlier run, when the system had no
                // store. It must not stay behind unused in plain text.
                file(directory).delete()?;
            }
            Ok(OpenedStore {
                store: Box::new(store),
                file_directory: None,
            })
        }
        Err(StoreError::Unavailable { source }) => match file_directory {
            Some(directory) => Ok(OpenedStore {
                store: Box::new(file(directory.clone())),
                file_directory: Some(directory),
            }),
            None => Err(StoreError::Unavailable { source }),
        },
        // A store that exists and fails is not replaced by a weaker one.
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use seriousx_auth::Secret;

    use super::*;

    /// Stands in for the system's store. No test calls it.
    struct SystemStore;

    impl CredentialStore for SystemStore {
        fn save(&self, _: &Secret) -> Result<(), StoreError> {
            unreachable!("the choice saves nothing in the system's store")
        }

        fn load(&self) -> Result<Option<Secret>, StoreError> {
            unreachable!("the choice loads nothing")
        }

        fn delete(&self) -> Result<(), StoreError> {
            unreachable!("the choice deletes nothing in the system's store")
        }
    }

    fn notice_of(file_directory: Option<PathBuf>) -> String {
        let opened = OpenedStore {
            store: Box::new(SystemStore),
            file_directory,
        };
        let mut output = Vec::new();
        opened.write_notice(&mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    #[test]
    fn the_system_store_needs_no_notice() {
        assert_eq!(notice_of(None), "");
    }

    #[test]
    fn the_file_store_is_announced_with_its_directory() {
        let directory = PathBuf::from("data").join("seriousx");

        let notice = notice_of(Some(directory.clone()));

        assert!(
            notice.contains(&directory.display().to_string()),
            "{notice}"
        );
        assert!(notice.contains("not encrypted"), "{notice}");
    }

    #[cfg(all(unix, not(target_os = "android")))]
    mod choice {
        use std::fs;

        use seriousx_auth::FileStore;

        use super::*;

        const TOKEN: &str = "fake-refresh-token";

        /// A directory of its own for one test, removed when the test ends.
        struct TestDir(PathBuf);

        impl TestDir {
            fn new(test_name: &str) -> Self {
                let path = std::env::temp_dir().join(format!(
                    "seriousx-app-test-{}-{test_name}",
                    std::process::id()
                ));
                let _ = fs::remove_dir_all(&path);
                Self(path)
            }
        }

        impl Drop for TestDir {
            fn drop(&mut self) {
                // A failed clean-up must not hide the test's own result.
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        fn unavailable() -> Result<SystemStore, StoreError> {
            Err(StoreError::Unavailable { source: None })
        }

        fn token() -> Secret {
            Secret::new(TOKEN.to_owned()).unwrap()
        }

        #[test]
        fn an_available_system_store_is_used_and_a_left_token_file_is_deleted() {
            let directory = TestDir::new("available");
            FileStore::new(directory.0.clone()).save(&token()).unwrap();

            let opened =
                choose(Ok(SystemStore), Some(directory.0.clone()), FileStore::new).unwrap();

            assert_eq!(opened.file_directory, None);
            assert!(
                FileStore::new(directory.0.clone())
                    .load()
                    .unwrap()
                    .is_none()
            );
        }

        #[test]
        fn a_system_with_no_store_uses_the_file_store() {
            let directory = TestDir::new("unavailable");

            let opened = choose(unavailable(), Some(directory.0.clone()), FileStore::new).unwrap();

            assert_eq!(opened.file_directory.as_ref(), Some(&directory.0));
            opened.store.save(&token()).unwrap();
            assert_eq!(opened.store.load().unwrap().unwrap().expose(), TOKEN);
        }

        #[test]
        fn a_failing_system_store_is_not_replaced() {
            let directory = TestDir::new("failing");
            let failing: Result<SystemStore, StoreError> = Err(StoreError::Unexpected {
                condition: "a test failure",
            });

            let result = choose(failing, Some(directory.0.clone()), FileStore::new);

            assert!(matches!(
                result.map(|_| ()),
                Err(StoreError::Unexpected { .. })
            ));
            assert!(!directory.0.exists());
        }

        #[cfg(not(target_os = "macos"))]
        fn in_a_snap(
            directory: &TestDir,
            secret: Result<PortalSecret, StoreError>,
        ) -> Result<Option<OpenedStore>, StoreError> {
            choose_in_snap(secret, Some(&directory.0), None, FileStore::new)
        }

        #[cfg(not(target_os = "macos"))]
        fn secret() -> Result<PortalSecret, StoreError> {
            Ok(PortalSecret::from_bytes(&[7; 64]))
        }

        #[cfg(not(target_os = "macos"))]
        #[test]
        fn a_sign_in_that_is_not_encrypted_is_moved_in_a_snap() {
            let directory = TestDir::new("moved");
            FileStore::new(directory.0.clone()).save(&token()).unwrap();

            let opened = in_a_snap(&directory, secret()).unwrap().unwrap();

            assert_eq!(opened.file_directory, None, "no notice");
            assert_eq!(opened.store.load().unwrap().unwrap().expose(), TOKEN);
            let names: Vec<_> = fs::read_dir(&directory.0)
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect();
            assert_eq!(names, ["sealed-refresh-token"]);
            // And it is there in the next run.
            let again = in_a_snap(&directory, secret()).unwrap().unwrap();
            assert_eq!(again.store.load().unwrap().unwrap().expose(), TOKEN);
        }

        #[cfg(not(target_os = "macos"))]
        #[test]
        fn a_move_that_fails_loses_nothing() {
            let directory = TestDir::new("not-moved");
            FileStore::new(directory.0.clone()).save(&token()).unwrap();
            // A folder where the encrypted file has to be.
            fs::create_dir_all(directory.0.join("sealed-refresh-token/in-the-way")).unwrap();

            assert!(in_a_snap(&directory, secret()).is_err());

            let plain = FileStore::new(directory.0.clone()).load().unwrap();
            assert_eq!(plain.unwrap().expose(), TOKEN);
        }

        #[cfg(not(target_os = "macos"))]
        #[test]
        fn only_a_desktop_without_a_secret_leads_to_the_usual_stores() {
            let directory = TestDir::new("no-secret");
            let none = in_a_snap(&directory, Err(StoreError::Unavailable { source: None }));
            assert!(none.unwrap().is_none());

            let failed = in_a_snap(
                &directory,
                Err(StoreError::Unexpected {
                    condition: "the user did not unlock the keyring",
                }),
            );
            assert!(matches!(failed, Err(StoreError::Unexpected { .. })));
        }

        #[cfg(not(target_os = "macos"))]
        #[test]
        fn only_the_clients_own_snap_counts() {
            for (name, own) in [
                (None, false),
                (Some("code"), false),
                (Some("seriousx"), true),
            ] {
                let env = |key: &str| name.filter(|_| key == "SNAP_NAME").map(Into::into);
                assert_eq!(in_snap(env), own, "{name:?}");
            }
        }

        #[test]
        fn no_store_and_no_data_directory_is_an_error() {
            let result = choose(unavailable(), None, FileStore::new);

            assert!(matches!(
                result.map(|_| ()),
                Err(StoreError::Unavailable { .. })
            ));
        }
    }
}
