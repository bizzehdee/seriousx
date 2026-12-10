//! The client that sends the sign-in requests.

use crate::{client_id::ClientId, endpoints::Endpoints, error::AuthError, http::Http};

/// Sends the requests of the sign-in chain.
///
/// Each step of the chain adds its methods in its own module.
pub struct AuthClient {
    pub(crate) http: Http,
    pub(crate) client_id: ClientId,
    pub(crate) endpoints: Endpoints,
}

impl AuthClient {
    /// Creates a client for the given client ID and endpoints.
    pub fn new(client_id: ClientId, endpoints: Endpoints) -> Result<Self, AuthError> {
        Ok(Self {
            http: Http::new()?,
            client_id,
            endpoints,
        })
    }
}
