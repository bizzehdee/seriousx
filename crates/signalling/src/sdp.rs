//! The SDP exchange with the console.
//!
//! The requests and the body of the offer request are ported from
//! `xbox-xcloud-player` (see `NOTICE`).

use std::{
    future::Future,
    time::{Duration, Instant},
};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    client::{Request, SignallingClient},
    error::SignallingError,
    exchange_response::Awaited,
    session::Session,
};

const SDP_SUFFIX: &str = "/sdp";
/// The interval of the reference.
const POLL_INTERVAL: Duration = Duration::from_millis(500);
const MAX_SDP_BYTES: usize = 64 * 1024;

#[derive(Deserialize)]
struct Answer {
    sdp: String,
}

impl SignallingClient {
    /// Sends the SDP offer to `session` and returns the SDP answer of the
    /// console.
    ///
    /// Neither text is logged: both hold ICE passwords and network
    /// addresses. `sleep` and `now` are parameters so that a test needs no
    /// real wait.
    pub async fn exchange_sdp<S, F>(
        &self,
        session: &Session,
        offer: &str,
        timeout: Duration,
        sleep: S,
        now: impl Fn() -> Instant,
    ) -> Result<String, SignallingError>
    where
        S: Fn(Duration) -> F,
        F: Future<Output = ()>,
    {
        let path = format!("{}{SDP_SUFFIX}", session.path());
        let body = offer_body(offer);
        let request = Request::Post {
            path: &path,
            body: &body,
        };
        self.exchange(request, |reply| Ok(reply.require_success()?))
            .await?;
        tracing::info!("SDP offer sent");

        let awaited = Awaited {
            name: "sdp-answer",
            path: &path,
            interval: POLL_INTERVAL,
            what: "SDP answer",
            timeout,
        };
        let text = self.exchange_response(&awaited, sleep, now).await?;
        let answer: Answer =
            serde_json::from_str(&text).map_err(|_| SignallingError::InvalidField {
                field: "exchangeResponse",
            })?;
        if !is_sdp(&answer.sdp) {
            return Err(SignallingError::InvalidField { field: "sdp" });
        }
        tracing::info!("SDP answer received");
        Ok(answer.sdp)
    }
}

/// The body of the reference. The version ranges tell the console which
/// versions of each data channel protocol the client speaks.
fn offer_body(offer: &str) -> Value {
    json!({
        "messageType": "offer",
        "sdp": offer,
        "requestId": "1",
        "configuration": {
            "chatConfiguration": {
                "bytesPerSample": 2,
                "expectedClipDurationMs": 20,
                "format": { "codec": "opus", "container": "webm" },
                "numChannels": 1,
                "sampleFrequencyHz": 24000,
            },
            "chat": { "minVersion": 1, "maxVersion": 1 },
            "control": { "minVersion": 1, "maxVersion": 3 },
            "input": { "minVersion": 1, "maxVersion": 9 },
            "message": { "minVersion": 1, "maxVersion": 1 },
            "reliableinput": { "minVersion": 9, "maxVersion": 9 },
            "unreliableinput": { "minVersion": 9, "maxVersion": 9 },
        },
    })
}

/// Whether `text` can be an SDP: not empty, within the size limit, and with
/// no control character other than a line end.
fn is_sdp(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_SDP_BYTES
        && text
            .chars()
            .all(|character| !character.is_control() || matches!(character, '\r' | '\n'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_sdp_has_lines_and_no_other_control_character() {
        assert!(is_sdp("v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\n"));
        assert!(!is_sdp(""));
        assert!(!is_sdp("v=0\u{0}"));
        assert!(!is_sdp("v=0\u{1b}[2J"));
        assert!(!is_sdp(&"a".repeat(MAX_SDP_BYTES + 1)));
    }
}
