//! The delivery of the MSAL token to a session.
//!
//! The request is ported from `xbox-xcloud-player` (see `NOTICE`).

use serde_json::json;

use crate::{
    client::{Request, SignallingClient},
    error::SignallingError,
    session::Session,
};

const CONNECT_SUFFIX: &str = "/connect";

impl SignallingClient {
    /// Requests an MSAL token and sends it to `session`, which passes it to
    /// the console to log the user in.
    pub(crate) async fn send_msal_token(&self, session: &Session) -> Result<(), SignallingError> {
        let token = self.tokens().msal_token().await?;
        let path = format!("{}{CONNECT_SUFFIX}", session.path());
        let body = json!({ "userToken": token.token.expose() });
        let request = Request::Post {
            path: &path,
            body: &body,
        };

        self.exchange(request, |reply| {
            self.capture("msal-delivery", reply.body());
            Ok(reply.require_success()?)
        })
        .await?;

        tracing::info!("MSAL token sent to the session");
        Ok(())
    }
}
