//! Storage of the refresh token between runs.

use std::error::Error;

use crate::secret::Secret;

/// Saves, loads and deletes the refresh token.
///
/// The refresh token is the only token the client stores.
pub trait CredentialStore: Send + Sync {
    /// Stores the refresh token, replacing a stored one.
    fn save(&self, refresh_token: &Secret) -> Result<(), StoreError>;

    /// Returns the stored refresh token, or `None` when nothing is stored.
    fn load(&self) -> Result<Option<Secret>, StoreError>;

    /// Deletes the stored refresh token. Succeeds when nothing is stored.
    fn delete(&self) -> Result<(), StoreError>;
}

/// A credential store operation failed.
///
/// No variant holds a stored value.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The store does not exist on this system, or it refused access.
    #[error("the credential store is not available")]
    Unavailable {
        /// The reason the platform gave, when it gave one.
        #[source]
        source: Option<Box<dyn Error + Send + Sync>>,
    },
    /// The platform reported a failure during the operation.
    #[error("the credential store failed")]
    Failed {
        /// The failure the platform reported.
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },
    /// The token is longer than the store accepts.
    #[error("the credential is longer than the credential store accepts")]
    TooLong,
    /// The token file or its directory is not protected from other users,
    /// so the store did not use it.
    #[error("the token file is not protected: {reason}")]
    Insecure {
        /// A fixed description of what is wrong.
        reason: &'static str,
    },
    /// The stored value is not a token the client could have saved.
    #[error("the stored credential is not valid")]
    InvalidStoredValue,
    /// The store reported a condition the client does not expect.
    #[error("the credential store reported an unexpected condition: {condition}")]
    Unexpected {
        /// A fixed name for the condition.
        condition: &'static str,
    },
}
