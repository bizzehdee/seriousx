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
    session::{Session, is_title_id},
    text::{is_display_text, is_identifier},
};

const STATE_SUFFIX: &str = "/state";
/// The interval of the reference.
const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// How often the state is asked for while there is no free server: a wait of
/// minutes needs no half seconds.
const QUEUE_POLL_INTERVAL: Duration = Duration::from_secs(5);
/// How long the client waits for a free server.
const QUEUE_LIMIT: Duration = Duration::from_secs(60 * 60);
const WAIT_TIME_PATH: &str = "/v1/waittime";
/// A longer estimate than a day is not believed.
const MAX_WAIT_SECS: u64 = 86_400;

const QUEUED: &str = "WaitingForResources";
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

/// The queue for a free server of Xbox Cloud Gaming.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Queue {
    /// The session waits for a server, for about this long if the service
    /// says.
    Waiting(Option<Duration>),
    /// A server was found, and the session starts.
    Over,
}

/// The time that a session waits, as the service estimates it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WaitTimeResponse {
    estimated_total_wait_time_in_seconds: u64,
}

/// The queue of a cloud session: the game to ask the time for, and who is
/// told.
struct QueueWatch<'a> {
    title_id: &'a str,
    tell: &'a mut dyn FnMut(Queue),
    /// Since when the session waits, if it did.
    since: Option<Instant>,
    waiting: bool,
    estimate: Option<Duration>,
}

enum State {
    /// The session waits for a free server.
    Queued,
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
            QUEUED => State::Queued,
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
        self.wait(session, timeout, sleep, now, None).await
    }

    /// Waits as [`SignallingClient::wait_until_ready`] does for a session of
    /// the cloud game `title_id` (#235).
    ///
    /// While Xbox Cloud Gaming has no free server, `timeout` does not run,
    /// and starts when the queue ends; the queue has a limit of an hour.
    /// `tell` is told when the queue starts, with the time that the service
    /// estimates, and when it is over.
    pub async fn wait_for_server<S, F>(
        &self,
        session: &Session,
        title_id: &str,
        timeout: Duration,
        sleep: S,
        now: impl Fn() -> Instant,
        mut tell: impl FnMut(Queue),
    ) -> Result<(), SignallingError>
    where
        S: Fn(Duration) -> F,
        F: Future<Output = ()>,
    {
        if !is_title_id(title_id) {
            return Err(SignallingError::InvalidTitleId);
        }
        let queue = QueueWatch {
            title_id,
            tell: &mut tell,
            since: None,
            waiting: false,
            estimate: None,
        };
        self.wait(session, timeout, sleep, now, Some(queue)).await
    }

    async fn wait<S, F>(
        &self,
        session: &Session,
        timeout: Duration,
        sleep: S,
        now: impl Fn() -> Instant,
        mut queue: Option<QueueWatch<'_>>,
    ) -> Result<(), SignallingError>
    where
        S: Fn(Duration) -> F,
        F: Future<Output = ()>,
    {
        let path = format!("{}{STATE_SUFFIX}", session.path());
        let mut start = now();
        let mut token_sent = false;
        loop {
            let state = self.state(&path).await?;
            if let Some(queue) = &mut queue {
                if matches!(state, State::Queued) {
                    self.wait_in_queue(queue, now()).await?;
                    sleep(QUEUE_POLL_INTERVAL).await;
                    continue;
                }
                if queue.waiting {
                    queue.waiting = false;
                    start = now();
                    tracing::info!("a cloud server was found");
                    (queue.tell)(Queue::Over);
                }
            }
            let last_state = match state {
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
                State::Queued => QUEUED.to_owned(),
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

    /// Notes at `now` that the session of `queue` waits for a server.
    async fn wait_in_queue(
        &self,
        queue: &mut QueueWatch<'_>,
        now: Instant,
    ) -> Result<(), SignallingError> {
        let since = match queue.since {
            Some(since) => since,
            None => {
                queue.since = Some(now);
                queue.estimate = self.wait_time(queue.title_id).await;
                now
            }
        };
        if !queue.waiting {
            queue.waiting = true;
            tracing::info!(estimate = ?queue.estimate, "waiting for a free cloud server");
            (queue.tell)(Queue::Waiting(queue.estimate));
        }
        if now.saturating_duration_since(since) >= QUEUE_LIMIT {
            return Err(SignallingError::QueueTimedOut { limit: QUEUE_LIMIT });
        }
        Ok(())
    }

    /// How long the service estimates that a session of `title_id` waits.
    /// None when it does not say: the wait goes on without it.
    async fn wait_time(&self, title_id: &str) -> Option<Duration> {
        let path = format!("{WAIT_TIME_PATH}/{title_id}");
        let answer = self
            .exchange(Request::Get { path: &path }, |reply| {
                Ok(reply.success_json::<WaitTimeResponse>()?)
            })
            .await
            .inspect_err(|error| tracing::info!(%error, "the time of the wait is not known"))
            .ok()?;
        let seconds = answer.estimated_total_wait_time_in_seconds;
        (seconds <= MAX_WAIT_SECS).then(|| Duration::from_secs(seconds))
    }

    async fn state(&self, path: &str) -> Result<State, SignallingError> {
        self.exchange(Request::Get { path }, |reply| {
            self.capture("session-state", reply.body());
            State::from_response(reply.success_json()?)
        })
        .await
    }
}
