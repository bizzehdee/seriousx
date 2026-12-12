//! The client that sends the sign-in requests.

use crate::{
    client_id::ClientId,
    endpoints::Endpoints,
    error::AuthError,
    http::{Http, Reply},
    reply_capture::{self, ReplyCapture},
};

/// Sends the requests of the sign-in chain.
///
/// Each step of the chain adds its methods in its own module.
pub struct AuthClient {
    pub(crate) http: Http,
    pub(crate) client_id: ClientId,
    pub(crate) endpoints: Endpoints,
    capture: Option<ReplyCapture>,
}

impl AuthClient {
    /// Creates a client for the given client ID and endpoints.
    pub fn new(client_id: ClientId, endpoints: Endpoints) -> Result<Self, AuthError> {
        Ok(Self {
            http: Http::new()?,
            client_id,
            endpoints,
            capture: None,
        })
    }

    /// Gives each reply of the token chain to `capture`, with its name, as
    /// it was received and whatever its status, but with every string
    /// replaced by a placeholder of the same shape except in the fields
    /// that hold no secret. No token reaches `capture`.
    ///
    /// The names are `device-code`, `device-code-token` (each poll),
    /// `microsoft-refresh`, `xbox-user-token`, `xsts-token-web`,
    /// `xsts-token-gssv`, `msal-token` and `streaming-token`.
    ///
    /// This is for recording fixtures. A reply can still name the account
    /// through a kept field, so `capture` must keep it private.
    pub fn with_reply_capture(
        mut self,
        capture: impl Fn(&'static str, &[u8]) + Send + Sync + 'static,
    ) -> Self {
        self.capture = Some(Box::new(capture));
        self
    }

    /// Hands the redacted body of `reply` to the capture, when there is one.
    pub(crate) fn capture(&self, name: &'static str, reply: &Reply) {
        if let Some(capture) = &self.capture {
            capture(name, &reply_capture::redact(reply.body()));
        }
    }
}
