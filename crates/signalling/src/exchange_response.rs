//! The wait for the console's reply to an offer or to candidates.
//!
//! The request and the "not yet" status are ported from `xbox-xcloud-player`
//! (see `NOTICE`).

use std::{
    future::Future,
    time::{Duration, Instant},
};

use reqwest::StatusCode;
use serde::Deserialize;

use crate::{
    client::{Request, SignallingClient},
    error::SignallingError,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExchangeReply {
    /// A JSON text. Its content depends on the exchange.
    exchange_response: String,
}

/// What one exchange waits for.
pub(crate) struct Awaited<'a> {
    /// The name of the exchange, for a capture of the reply.
    pub(crate) name: &'static str,
    /// The path of the request.
    pub(crate) path: &'a str,
    /// The interval of the reference.
    pub(crate) interval: Duration,
    /// What the console is to send, for an error message.
    pub(crate) what: &'static str,
    /// How long to wait.
    pub(crate) timeout: Duration,
}

impl SignallingClient {
    /// Asks for the console's reply until the service has it, or until the
    /// time limit has passed. Returns the JSON text of the reply.
    pub(crate) async fn exchange_response<S, F>(
        &self,
        awaited: &Awaited<'_>,
        sleep: S,
        now: impl Fn() -> Instant,
    ) -> Result<String, SignallingError>
    where
        S: Fn(Duration) -> F,
        F: Future<Output = ()>,
    {
        let request = || Request::Get { path: awaited.path };
        let start = now();
        loop {
            let reply = self
                .exchange(request(), |reply| {
                    if reply.status == StatusCode::NO_CONTENT {
                        return Ok(None);
                    }
                    self.capture(awaited.name, reply.body());
                    let reply: ExchangeReply = reply.success_json()?;
                    Ok(Some(reply.exchange_response))
                })
                .await?;
            if let Some(text) = reply {
                return Ok(text);
            }

            if now().saturating_duration_since(start) >= awaited.timeout {
                return Err(SignallingError::ExchangeTimedOut {
                    what: awaited.what,
                    timeout: awaited.timeout,
                });
            }
            sleep(awaited.interval).await;
        }
    }
}
