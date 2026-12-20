//! The session of the `session` subcommand: start, wait until ready, stop.

use std::{
    future::Future,
    io::{self, Write},
    time::{Duration, Instant},
};

use seriousx_signalling::{Console, SignallingClient, SignallingError};

/// Asks the user which console to use.
pub type AskConsole<'a> = &'a dyn Fn(&[Console]) -> ConsoleAnswer;

/// What came of asking which console to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleAnswer {
    /// The console at this position in the list.
    Chosen(usize),
    /// The user was asked and gave no answer.
    NoAnswer,
    /// The user could not be asked, such as without a terminal.
    CannotAsk,
}

/// The subcommand could not report a ready session.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// The request for the console list failed.
    #[error("the console list could not be requested")]
    Consoles(#[source] SignallingError),
    /// The account has no console.
    #[error("the streaming service lists no console for the account")]
    NoConsole,
    /// The account has several consoles, and none was named.
    #[error("the account has {count} consoles; name one with --console (see `seriousx consoles`)")]
    SeveralConsoles {
        /// The number of consoles.
        count: usize,
    },
    /// The user was asked which console to use, and gave no answer.
    #[error("no console was chosen")]
    NoChoice,
    /// No console has the name or the server ID that was given.
    #[error("no console has that name or server ID (see `seriousx consoles`)")]
    ConsoleNotFound,
    /// Several consoles have the name that was given.
    #[error("{count} consoles have that name; give the server ID (see `seriousx consoles`)")]
    AmbiguousName {
        /// The number of consoles with the name.
        count: usize,
    },
    /// The request to start the session failed.
    #[error("the session could not be started")]
    Start(#[source] SignallingError),
    /// The session failed, or was not ready within the time limit.
    #[error("the session did not become ready")]
    NotReady(#[source] SignallingError),
    /// The session became ready, and the request to stop it failed.
    #[error("the session was ready, but it could not be stopped")]
    Stop(#[source] SignallingError),
    /// The result could not be written to the output.
    #[error("the output could not be written")]
    Output(#[from] io::Error),
}

/// Starts a session, waits until it is ready, reports the time that took,
/// and stops the session.
///
/// `wanted` is the name or the server ID of the console; without it the
/// account must have one console, or `ask` chooses among several. The session is stopped whether or not it
/// became ready, because nothing uses it afterwards. `sleep`, `now` and
/// `out` are parameters so that a test needs no wait, no real clock and no
/// terminal. Prints no token.
pub async fn run_session<S, F>(
    client: &SignallingClient,
    wanted: Option<&str>,
    ask: Option<AskConsole<'_>>,
    timeout: Duration,
    sleep: S,
    now: impl Fn() -> Instant,
    out: &mut impl Write,
) -> Result<(), SessionError>
where
    S: Fn(Duration) -> F,
    F: Future<Output = ()>,
{
    let list = client.consoles().await.map_err(SessionError::Consoles)?;
    let console = choose_or_ask(&list.consoles, wanted, ask)?;

    writeln!(out, "Starting a session on {}.", console.name())?;
    let start = now();
    let session = client
        .start_session(console)
        .await
        .map_err(SessionError::Start)?;
    writeln!(
        out,
        "Waiting up to {} seconds for the session to be ready.",
        timeout.as_secs()
    )?;
    out.flush()?;

    let waited = client
        .wait_until_ready(&session, timeout, sleep, &now)
        .await;
    if waited.is_ok() {
        writeln!(
            out,
            "The session was ready after {:.1} seconds.",
            now().saturating_duration_since(start).as_secs_f64()
        )?;
    }

    let stopped = client.stop_session(session).await;
    writeln!(
        out,
        "{}",
        match stopped {
            Ok(()) => "The session is stopped.",
            Err(_) => "The session could not be stopped.",
        }
    )?;

    // A session that did not become ready is the error to report, also
    // when the stop failed as well.
    waited.map_err(SessionError::NotReady)?;
    stopped.map_err(SessionError::Stop)
}

/// As `choose`, and when the account has several consoles and none was
/// named, `ask` chooses one, unless it cannot ask.
pub(crate) fn choose_or_ask<'a>(
    consoles: &'a [Console],
    wanted: Option<&str>,
    ask: Option<AskConsole<'_>>,
) -> Result<&'a Console, SessionError> {
    match (choose(consoles, wanted), ask) {
        (Err(several @ SessionError::SeveralConsoles { .. }), Some(ask)) => match ask(consoles) {
            ConsoleAnswer::Chosen(position) => consoles.get(position).ok_or(SessionError::NoChoice),
            ConsoleAnswer::NoAnswer => Err(SessionError::NoChoice),
            // Without anyone to ask, the console must be named (#205).
            ConsoleAnswer::CannotAsk => Err(several),
        },
        (chosen, _) => chosen,
    }
}

/// Chooses the console that has the server ID `wanted`, or else the one
/// console that has that name. Without `wanted`, the account's one console.
pub(crate) fn choose<'a>(
    consoles: &'a [Console],
    wanted: Option<&str>,
) -> Result<&'a Console, SessionError> {
    let Some(wanted) = wanted else {
        return match consoles {
            [] => Err(SessionError::NoConsole),
            [console] => Ok(console),
            _ => Err(SessionError::SeveralConsoles {
                count: consoles.len(),
            }),
        };
    };

    if let Some(console) = consoles
        .iter()
        .find(|console| console.server_id() == wanted)
    {
        return Ok(console);
    }
    let named: Vec<_> = consoles
        .iter()
        .filter(|console| console.name() == wanted)
        .collect();
    match named.as_slice() {
        [] => Err(SessionError::ConsoleNotFound),
        [console] => Ok(console),
        _ => Err(SessionError::AmbiguousName { count: named.len() }),
    }
}
