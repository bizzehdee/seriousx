//! Failures of the requests to the streaming service.

use seriousx_auth::AuthError;

/// A request to the streaming service failed.
///
/// No variant holds a response body, a request URL or a token.
#[derive(Debug, thiserror::Error)]
pub enum SignallingError {
    /// A token could not be obtained, or the HTTP exchange failed.
    #[error(transparent)]
    Auth(#[from] AuthError),
    /// The streaming token names no default region, so no address is known
    /// for the request.
    #[error("the streaming service named no default region")]
    NoDefaultRegion,
    /// A field of the response holds a value the client does not accept.
    #[error("the response from the streaming service holds a value that is not accepted: {field}")]
    InvalidField {
        /// The name of the field.
        field: &'static str,
    },
}
