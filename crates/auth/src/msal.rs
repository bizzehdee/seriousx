//! The MSAL token, which logs the user in on the console when a session starts.
//!
//! The request is ported from `xal-node` (see `NOTICE`).

use serde::Deserialize;

use crate::{
    client::AuthClient,
    error::{AuthError, Service},
    secret::Secret,
};

const TOKEN_PATH: &str = "/oauth20_token.srf";
const SCOPE: &str =
    "service::http://Passport.NET/purpose::PURPOSE_XBOX_CLOUD_CONSOLE_TRANSFER_TOKEN";
const SERVICE: Service = Service::MicrosoftLive;

/// The token that the streaming service passes to the console.
#[derive(Debug)]
pub struct MsalToken {
    /// The token value.
    pub token: Secret,
}

#[derive(Deserialize)]
struct MsalTokenResponse {
    access_token: Secret,
}

impl AuthClient {
    /// Exchanges the refresh token for an MSAL token.
    ///
    /// The token is short-lived: request it immediately before a session
    /// start.
    pub async fn request_msal_token(&self, refresh_token: &Secret) -> Result<MsalToken, AuthError> {
        let request = self
            .http
            .post(self.endpoints.url(SERVICE, TOKEN_PATH))
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("scope", SCOPE),
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token.expose()),
            ]);

        let reply = self.http.send(SERVICE, request).await?;
        self.capture("msal-token", &reply);
        let response: MsalTokenResponse = reply.success_json()?;

        tracing::info!("MSAL token issued");
        Ok(MsalToken {
            token: response.access_token,
        })
    }
}
