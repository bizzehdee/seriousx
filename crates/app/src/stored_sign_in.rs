//! The use of the stored sign-in by a subcommand that does not sign in.

use seriousx_auth::{AuthError, TokenManager};

/// The stored sign-in could not be used.
#[derive(Debug, thiserror::Error)]
pub enum StoredSignInError {
    /// No sign-in is stored.
    #[error("no sign-in is stored; run `seriousx sign-in` first")]
    Missing,
    /// Microsoft rejected the stored sign-in. It is deleted.
    #[error("the stored sign-in no longer works; run `seriousx sign-in`")]
    Rejected,
    /// The stored sign-in could not be loaded or refreshed.
    #[error("the stored sign-in could not be used")]
    Auth(#[source] AuthError),
}

/// Makes `manager` use the stored sign-in.
pub async fn use_stored_sign_in(manager: &TokenManager) -> Result<(), StoredSignInError> {
    match manager.restore().await {
        Ok(true) => Ok(()),
        Ok(false) => Err(StoredSignInError::Missing),
        Err(AuthError::RefreshRejected { .. }) => Err(StoredSignInError::Rejected),
        Err(error) => Err(StoredSignInError::Auth(error)),
    }
}
