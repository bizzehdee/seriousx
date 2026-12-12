//! The refresh of the Microsoft tokens.
//!
//! The request is ported from `xal-node` (see `NOTICE`).

use reqwest::{StatusCode, header::CACHE_CONTROL};

use crate::{
    client::AuthClient,
    device_code::{
        MicrosoftTokens, OAuthErrorResponse, SCOPE, TOKEN_PATH, TokenResponse, plain_error_code,
    },
    error::{AuthError, Service},
    secret::Secret,
};

const SERVICE: Service = Service::MicrosoftLogin;
const CACHE_CONTROL_VALUE: &str = "no-store, must-revalidate, no-cache";
const UNRECOGNISED_CODE: &str = "unrecognised";

impl AuthClient {
    /// Exchanges the refresh token for a new access token and refresh token.
    ///
    /// Returns [`AuthError::RefreshRejected`] when the refresh token no
    /// longer works and the user must sign in again.
    pub async fn refresh_microsoft_tokens(
        &self,
        refresh_token: &Secret,
    ) -> Result<MicrosoftTokens, AuthError> {
        let request = self
            .http
            .post(self.endpoints.url(SERVICE, TOKEN_PATH))
            .header(CACHE_CONTROL, CACHE_CONTROL_VALUE)
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token.expose()),
                ("scope", SCOPE),
            ]);
        let reply = self.http.send(SERVICE, request).await?;
        self.capture("microsoft-refresh", &reply);

        if reply.status == StatusCode::BAD_REQUEST {
            // The reference treats every HTTP 400 as a refresh token that
            // no longer works, whatever the body holds.
            let code = reply.json::<OAuthErrorResponse>().map_or_else(
                |_| UNRECOGNISED_CODE.to_owned(),
                |body| plain_error_code(&body.error),
            );
            return Err(AuthError::RefreshRejected { code });
        }

        let tokens: TokenResponse = reply.success_json()?;
        tracing::info!("Microsoft tokens refreshed");
        Ok(tokens.into())
    }
}
