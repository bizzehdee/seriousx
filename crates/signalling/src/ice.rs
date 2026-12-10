//! The exchange of ICE candidates with the console.
//!
//! The requests and the form of the candidates are ported from
//! `xbox-xcloud-player` (see `NOTICE`).

use std::{
    future::Future,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use seriousx_core::IceCandidate;

use crate::{
    client::{Request, SignallingClient},
    error::SignallingError,
    exchange_response::Awaited,
    session::Session,
    text::{is_display_text, is_identifier},
};

const ICE_SUFFIX: &str = "/ice";
/// The interval of the reference.
const POLL_INTERVAL: Duration = Duration::from_millis(1000);
/// An entry of the console's list that marks its end and is no candidate.
const END_OF_CANDIDATES: &str = "a=end-of-candidates";
const MAX_CANDIDATES: usize = 64;
const MAX_CANDIDATE_BYTES: usize = 512;
const MAX_MID_BYTES: usize = 16;

/// A candidate of the client, with the fields of the reference.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sent<'a> {
    candidate: &'a str,
    sdp_mid: Option<&'a str>,
    sdp_m_line_index: Option<u32>,
    username_fragment: Option<&'a str>,
}

/// A candidate of the console. The types of the two indexes are not known
/// from a recorded reply, so both a text and a number are read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Received {
    candidate: String,
    #[serde(default)]
    sdp_mid: Option<Value>,
    #[serde(default)]
    sdp_m_line_index: Option<Value>,
}

impl SignallingClient {
    /// Sends the client's candidates to `session` and returns the
    /// candidates of the console.
    ///
    /// No candidate is logged: each holds a network address. `sleep` and
    /// `now` are parameters so that a test needs no real wait.
    pub async fn exchange_ice<S, F>(
        &self,
        session: &Session,
        candidates: &[IceCandidate],
        timeout: Duration,
        sleep: S,
        now: impl Fn() -> Instant,
    ) -> Result<Vec<IceCandidate>, SignallingError>
    where
        S: Fn(Duration) -> F,
        F: Future<Output = ()>,
    {
        let path = format!("{}{ICE_SUFFIX}", session.path());
        let texts = candidates
            .iter()
            .map(sent_text)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| SignallingError::InvalidRequest)?;
        let body = json!({ "candidates": texts });
        let request = Request::Post {
            path: &path,
            body: &body,
        };
        self.exchange(request, |reply| Ok(reply.require_success()?))
            .await?;
        tracing::info!(count = candidates.len(), "ICE candidates sent");

        let awaited = Awaited {
            name: "ice-candidates",
            path: &path,
            interval: POLL_INTERVAL,
            what: "ICE candidates",
            timeout,
        };
        let text = self.exchange_response(&awaited, sleep, now).await?;
        let received: Vec<Received> =
            serde_json::from_str(&text).map_err(|_| invalid("exchangeResponse"))?;
        if received.len() > MAX_CANDIDATES {
            return Err(invalid("exchangeResponse"));
        }
        let candidates = received
            .into_iter()
            .filter(|received| received.candidate != END_OF_CANDIDATES)
            .map(candidate)
            .collect::<Result<Vec<_>, _>>()?;
        tracing::info!(count = candidates.len(), "ICE candidates received");
        Ok(candidates)
    }
}

fn invalid(field: &'static str) -> SignallingError {
    SignallingError::InvalidField { field }
}

/// The JSON text of one candidate of the client. The struct is written
/// directly, so that the fields keep the order of the reference.
fn sent_text(candidate: &IceCandidate) -> Result<String, serde_json::Error> {
    serde_json::to_string(&Sent {
        candidate: &candidate.candidate,
        sdp_mid: candidate.sdp_mid.as_deref(),
        sdp_m_line_index: candidate.sdp_m_line_index,
        username_fragment: candidate.username_fragment.as_deref(),
    })
}

fn candidate(received: Received) -> Result<IceCandidate, SignallingError> {
    if received.candidate.is_empty() || !is_display_text(&received.candidate, MAX_CANDIDATE_BYTES) {
        return Err(invalid("candidate"));
    }
    let sdp_mid = match received.sdp_mid {
        None | Some(Value::Null) => None,
        Some(Value::String(mid)) if is_identifier(&mid, MAX_MID_BYTES) => Some(mid),
        Some(Value::Number(mid)) => Some(mid.to_string()),
        Some(_) => return Err(invalid("sdpMid")),
    };
    let sdp_m_line_index = match received.sdp_m_line_index {
        None | Some(Value::Null) => None,
        Some(Value::Number(index)) => Some(
            index
                .as_u64()
                .and_then(|index| u32::try_from(index).ok())
                .ok_or(invalid("sdpMLineIndex"))?,
        ),
        Some(Value::String(index)) => Some(index.parse().map_err(|_| invalid("sdpMLineIndex"))?),
        Some(_) => return Err(invalid("sdpMLineIndex")),
    };
    Ok(IceCandidate {
        candidate: received.candidate,
        sdp_mid,
        sdp_m_line_index,
        username_fragment: None,
    })
}
