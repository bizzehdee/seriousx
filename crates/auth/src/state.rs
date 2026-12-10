//! The sign-in state that a user interface displays.

use std::time::SystemTime;

/// The sign-in state. A user interface displays this state and nothing more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthState {
    /// No refresh token is stored, or the stored one no longer works.
    SignedOut,
    /// The user must open the URL and enter the code.
    AwaitingUser {
        /// The address the user opens on any device.
        url: String,
        /// The short code the user enters there.
        code: String,
        /// When the code stops working.
        expires_at: SystemTime,
    },
    /// The client holds valid tokens.
    SignedIn,
    /// The sign-in ended with a failure.
    Failed,
}
