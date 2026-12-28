//! The Microsoft device code flow: request a code, then poll until the user signs in.
//!
//! The two requests are ported from `xal-node` (see `NOTICE`). The polling
//! rules follow RFC 8628 and the Microsoft identity platform documentation,
//! not the reference, which retries every second after any error.

use std::{
    future::Future,
    time::{Duration, SystemTime},
};

use reqwest::{StatusCode, Url};
use serde::Deserialize;

use crate::{
    client::AuthClient,
    error::{AuthError, Service},
    secret::Secret,
    state::AuthState,
};

const DEVICE_CODE_PATH: &str = "/consumers/oauth2/v2.0/devicecode";
pub(crate) const TOKEN_PATH: &str = "/consumers/oauth2/v2.0/token";
pub(crate) const SCOPE: &str = "xboxlive.signin openid profile offline_access";
const DEVICE_CODE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

const SERVICE: Service = Service::MicrosoftLogin;

/// RFC 8628, section 3.2: the interval when the response names none.
const DEFAULT_INTERVAL_SECS: u64 = 5;
/// RFC 8628, section 3.5: the increase after a `slow_down` answer.
const SLOW_DOWN_STEP: Duration = Duration::from_secs(5);
const MIN_INTERVAL: Duration = Duration::from_secs(1);
const MAX_INTERVAL: Duration = Duration::from_secs(60);
/// Microsoft documents 15 minutes. The limit bounds the number of polls
/// when a response names a longer lifetime.
const MAX_LIFETIME_SECS: u64 = 30 * 60;
const MAX_USER_CODE_LENGTH: usize = 64;
const MAX_ERROR_CODE_LENGTH: usize = 64;

/// A device code that waits for the user to sign in.
#[derive(Debug)]
pub struct DeviceCode {
    user_code: String,
    verification_uri: Url,
    expires_in: Duration,
    interval: Duration,
    device_code: Secret,
}

/// The Microsoft tokens of a completed sign-in.
#[derive(Debug)]
pub struct MicrosoftTokens {
    /// The access token that the Xbox user token request takes.
    pub access_token: Secret,
    /// The refresh token. It is the only token the client stores.
    pub refresh_token: Secret,
    /// How long the access token is valid, from the time of the response.
    pub expires_in: Duration,
}

#[derive(Deserialize)]
struct DeviceCodeResponse {
    device_code: Secret,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    #[serde(default = "default_interval_secs")]
    interval: u64,
}

fn default_interval_secs() -> u64 {
    DEFAULT_INTERVAL_SECS
}

#[derive(Deserialize)]
pub(crate) struct TokenResponse {
    access_token: Secret,
    refresh_token: Secret,
    expires_in: u64,
}

impl From<TokenResponse> for MicrosoftTokens {
    fn from(response: TokenResponse) -> Self {
        Self {
            access_token: response.access_token,
            refresh_token: response.refresh_token,
            expires_in: Duration::from_secs(response.expires_in),
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct OAuthErrorResponse {
    pub(crate) error: String,
}

impl DeviceCode {
    /// The short code the user enters.
    pub fn user_code(&self) -> &str {
        &self.user_code
    }

    /// The address the user opens on any device.
    pub fn verification_uri(&self) -> &str {
        self.verification_uri.as_str()
    }

    /// How long the code works, from the time of the response.
    pub fn expires_in(&self) -> Duration {
        self.expires_in
    }

    /// The state to display while the user signs in. `now` is the time the
    /// code was received.
    pub fn awaiting_user(&self, now: SystemTime) -> AuthState {
        AuthState::AwaitingUser {
            url: self.verification_uri().to_owned(),
            code: self.user_code.clone(),
            expires_at: now + self.expires_in,
        }
    }

    fn from_response(response: DeviceCodeResponse) -> Result<Self, AuthError> {
        let invalid = |field| AuthError::InvalidField {
            service: SERVICE,
            field,
        };

        // The code is shown on a terminal or a screen, so a control
        // character in it could rewrite what the user sees.
        let user_code = response.user_code;
        let printable = user_code.bytes().all(|byte| (0x20..0x7f).contains(&byte));
        if !(1..=MAX_USER_CODE_LENGTH).contains(&user_code.len()) || !printable {
            return Err(invalid("user_code"));
        }

        let verification_uri = Url::parse(&response.verification_uri)
            .ok()
            .filter(|url| url.scheme() == "https")
            .ok_or_else(|| invalid("verification_uri"))?;

        if !(1..=MAX_LIFETIME_SECS).contains(&response.expires_in) {
            return Err(invalid("expires_in"));
        }

        Ok(Self {
            user_code,
            verification_uri,
            expires_in: Duration::from_secs(response.expires_in),
            interval: Duration::from_secs(response.interval).clamp(MIN_INTERVAL, MAX_INTERVAL),
            device_code: response.device_code,
        })
    }
}

impl AuthClient {
    /// Asks Microsoft for a device code.
    pub async fn request_device_code(&self) -> Result<DeviceCode, AuthError> {
        let request = self
            .http
            .post(self.endpoints.url(SERVICE, DEVICE_CODE_PATH))
            .form(&[("client_id", self.client_id.as_str()), ("scope", SCOPE)]);

        let reply = self.http.send(SERVICE, request).await?;
        self.capture("device-code", &reply);
        let response: DeviceCodeResponse = reply.success_json()?;
        let code = DeviceCode::from_response(response)?;

        tracing::info!(
            expires_in_secs = code.expires_in.as_secs(),
            interval_secs = code.interval.as_secs(),
            "device code issued"
        );
        Ok(code)
    }

    /// Polls Microsoft until the user signs in, declines, or the code expires.
    ///
    /// A request that does not complete does not end the wait: the next one
    /// may. After a timeout the interval doubles (RFC 8628, section 3.5).
    ///
    /// `sleep` waits for the given time. It is a parameter so that tests do
    /// not wait; the application passes its runtime's sleep function.
    pub async fn poll_device_code<S, F>(
        &self,
        code: &DeviceCode,
        sleep: S,
    ) -> Result<MicrosoftTokens, AuthError>
    where
        S: Fn(Duration) -> F,
        F: Future<Output = ()>,
    {
        let mut interval = code.interval;
        let mut waited = Duration::ZERO;

        loop {
            sleep(interval).await;
            waited += interval;

            let request = self
                .http
                .post(self.endpoints.url(SERVICE, TOKEN_PATH))
                .form(&[
                    ("grant_type", DEVICE_CODE_GRANT),
                    ("client_id", self.client_id.as_str()),
                    ("device_code", code.device_code.expose()),
                ]);
            let reply = match self.http.send(SERVICE, request).await {
                Ok(reply) => reply,
                // Android lets an app that is not on the screen reach no
                // network, and the user is in the browser then (#287).
                Err(AuthError::Transport { source, .. }) => {
                    tracing::info!(
                        error = &source as &dyn std::error::Error,
                        "Microsoft was not reached; the sign-in still waits"
                    );
                    if source.is_timeout() {
                        interval = (interval * 2).min(MAX_INTERVAL);
                    }
                    if waited >= code.expires_in {
                        return Err(AuthError::SignInExpired);
                    }
                    continue;
                }
                Err(error) => return Err(error),
            };
            self.capture("device-code-token", &reply);

            if reply.status != StatusCode::BAD_REQUEST {
                let tokens: TokenResponse = reply.success_json()?;
                tracing::info!("device code sign-in completed");
                return Ok(tokens.into());
            }

            let error: OAuthErrorResponse = reply.json()?;
            match error.error.as_str() {
                "authorization_pending" => {}
                "slow_down" => interval = (interval + SLOW_DOWN_STEP).min(MAX_INTERVAL),
                "authorization_declined" | "access_denied" => {
                    return Err(AuthError::SignInDeclined);
                }
                "expired_token" => return Err(AuthError::SignInExpired),
                other => {
                    return Err(AuthError::SignInRejected {
                        code: plain_error_code(other),
                    });
                }
            }

            if waited >= code.expires_in {
                return Err(AuthError::SignInExpired);
            }
        }
    }
}

/// An error code from the server goes into an error message, so only a
/// value shaped like an OAuth error code is passed on.
pub(crate) fn plain_error_code(code: &str) -> String {
    let plain = (1..=MAX_ERROR_CODE_LENGTH).contains(&code.len())
        && code
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');
    if plain {
        code.to_owned()
    } else {
        "unrecognised".to_owned()
    }
}
