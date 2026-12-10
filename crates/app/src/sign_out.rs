//! The `sign-out` subcommand.

use std::io::{self, Write};

use seriousx_auth::{CredentialStore, StoreError};

/// The sign-out failed.
#[derive(Debug, thiserror::Error)]
pub enum SignOutError {
    /// The stored sign-in could not be deleted. It is still stored.
    #[error("the stored sign-in could not be deleted")]
    Store(#[from] StoreError),
    /// The result could not be written to the output.
    #[error("the output could not be written")]
    Output(#[from] io::Error),
}

/// Deletes the stored sign-in.
///
/// Needs no configuration and no network, so that it works when either is
/// missing. Deleting nothing is not an error.
pub fn sign_out(store: &dyn CredentialStore, out: &mut impl Write) -> Result<(), SignOutError> {
    store.delete()?;
    writeln!(
        out,
        "Signed out. No sign-in is stored. The next sign-in needs a code."
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use seriousx_auth::Secret;

    use super::*;

    /// Counts the deletions, and fails them when told to.
    struct CountingStore {
        deletions: AtomicUsize,
        fail: bool,
    }

    impl CountingStore {
        fn new(fail: bool) -> Self {
            Self {
                deletions: AtomicUsize::new(0),
                fail,
            }
        }
    }

    impl CredentialStore for CountingStore {
        fn save(&self, _: &Secret) -> Result<(), StoreError> {
            unreachable!("sign-out saves nothing")
        }

        fn load(&self) -> Result<Option<Secret>, StoreError> {
            unreachable!("sign-out loads nothing")
        }

        fn delete(&self) -> Result<(), StoreError> {
            self.deletions.fetch_add(1, Ordering::SeqCst);
            if self.fail {
                Err(StoreError::Unexpected {
                    condition: "a test failure",
                })
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn deletes_the_stored_sign_in_and_says_so() {
        let store = CountingStore::new(false);
        let mut output = Vec::new();

        sign_out(&store, &mut output).unwrap();

        assert_eq!(store.deletions.load(Ordering::SeqCst), 1);
        assert_eq!(
            String::from_utf8(output).unwrap(),
            "Signed out. No sign-in is stored. The next sign-in needs a code.\n"
        );
    }

    #[test]
    fn a_failed_deletion_is_an_error_and_prints_nothing() {
        let store = CountingStore::new(true);
        let mut output = Vec::new();

        let result = sign_out(&store, &mut output);

        assert!(matches!(result, Err(SignOutError::Store(_))), "{result:?}");
        assert!(output.is_empty());
    }
}
