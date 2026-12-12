//! The wait for a session to become ready.
//!
//! The state request and the order of the states are ported from
//! `xbox-xcloud-player`, the failed state from `greenlight` (see `NOTICE`).

use std::{
    future::Future,
    time::{Duration, Instant},
};

use serde::Deserialize;
use serde_json::Value;

use crate::{
    client::{Request, SignallingClient},
    error::SignallingError,
    session::Session,
    text::{is_display_text, is_identifier},
};

const STATE_SUFFIX: &str = "/state";
/// The interval of the reference.
const POLL_INTERVAL: Duration = Duration::from_millis(500);

const READY: &str = "Provisioned";
const WANTS_TOKEN: &str = "ReadyToConnect";
const FAILED: &str = "Failed";
const MAX_STATE_BYTES: usize = 64;
const MAX_REASON_BYTES: usize = 512;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StateResponse {
    state: String,
    #[serde(default)]
    error_details: Option<ErrorDetails>,
}

#[derive(Deserialize)]
struct ErrorDetails {
    #[serde(default)]
    code: Option<Value>,
    #[serde(default)]
    message: Option<Value>,
}

enum State {
    Ready,
    /// The session waits for the MSAL token.
    WantsToken,
    Failed {
        code: Option<String>,
        message: Option<String>,
    },
    /// Any other state, by its name.
    Pending(String),
}

impl State {
    fn from_response(response: StateResponse) -> Result<Self, SignallingError> {
        if !is_identifier(&response.state, MAX_STATE_BYTES) {
            return Err(SignallingError::InvalidField { field: "state" });
        }
        Ok(match response.state.as_str() {
            READY => State::Ready,
            WANTS_TOKEN => State::WantsToken,
            FAILED => {
                let details = response.error_details;
                State::Failed {
                    code: details.as_ref().and_then(|details| reason(&details.code)),
                    message: details
                        .as_ref()
                        .and_then(|details| reason(&details.message)),
                }
            }
            _ => State::Pending(response.state),
        })
    }
}

/// The text of a failure code or message. A value that cannot be shown is
/// left out, so that the failure is still reported.
fn reason(value: &Option<Value>) -> Option<String> {
    let text = match value.as_ref()? {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    is_display_text(&text, MAX_REASON_BYTES).then_some(text)
}

impl SignallingClient {
    /// Waits until `session` is ready for the connection.
    ///
    /// Asks for the state of the session until the service reports that it
    /// is ready or that it failed, or until `timeout` has passed. Sends the
    /// MSAL token when the session asks for it, one time. `sleep` and `now`
    /// are parameters so that a test needs no real wait.
    pub async fn wait_until_ready<S, F>(
        &self,
        session: &Session,
        timeout: Duration,
        sleep: S,
        now: impl Fn() -> Instant,
    ) -> Result<(), SignallingError>
    where
        S: Fn(Duration) -> F,
        F: Future<Output = ()>,
    {
        let path = format!("{}{STATE_SUFFIX}", session.path());
        let start = now();
        let mut token_sent = false;
        loop {
            let last_state = match self.state(&path).await? {
                State::Ready => {
                    tracing::info!("session ready");
                    return Ok(());
                }
                State::Failed { code, message } => {
                    return Err(SignallingError::SessionFailed { code, message });
                }
                State::WantsToken => {
                    if !token_sent {
                        self.send_msal_token(session).await?;
                        token_sent = true;
                    }
                    WANTS_TOKEN.to_owned()
                }
                State::Pending(name) => name,
            };

            if now().saturating_duration_since(start) >= timeout {
                return Err(SignallingError::SessionTimedOut {
                    timeout,
                    last_state,
                });
            }
            sleep(POLL_INTERVAL).await;
        }
    }

    async fn state(&self, path: &str) -> Result<State, SignallingError> {
        self.exchange(Request::Get { path }, |reply| {
            self.capture("session-state", reply.body());
            State::from_response(reply.success_json()?)
        })
        .await
    }
}
