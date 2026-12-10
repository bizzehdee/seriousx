//! The keepalive request of a session.
//!
//! The request, its interval and the two codes that end it are ported from
//! `xbox-xcloud-player` (see `NOTICE`).

use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;

use crate::{
    client::{Request, SignallingClient},
    error::SignallingError,
    session::Session,
};

/// How often the reference sends a keepalive request.
pub const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(30);

const KEEPALIVE_SUFFIX: &str = "/keepalive";
const ENDED_CODES: [&str; 2] = ["SessionNotActive", "SessionNotFound"];

/// What a keepalive reply says about the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keepalive {
    /// The session goes on.
    Active,
    /// The service no longer has the session, or it is not active. No
    /// further keepalive is of use.
    Ended,
}

#[derive(Deserialize)]
struct KeepaliveReply {
    #[serde(default)]
    code: Option<Value>,
}

impl SignallingClient {
    /// Tells the streaming service that `session` is still in use.
    pub async fn send_keepalive(&self, session: &Session) -> Result<Keepalive, SignallingError> {
        let path = format!("{}{KEEPALIVE_SUFFIX}", session.path());
        self.exchange(Request::PostEmpty { path: &path }, |reply| {
            // The code is read whatever the status is, as the reference does.
            let code = reply
                .json::<KeepaliveReply>()
                .ok()
                .and_then(|reply| reply.code);
            if let Some(Value::String(code)) = code
                && ENDED_CODES.contains(&code.as_str())
            {
                tracing::info!("the session has ended");
                return Ok(Keepalive::Ended);
            }
            reply.require_success()?;
            Ok(Keepalive::Active)
        })
        .await
    }
}
