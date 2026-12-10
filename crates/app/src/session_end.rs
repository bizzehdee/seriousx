//! The reason, in one plain sentence, that a session started from the UI
//! ended. The sentence names no console, address or code: the error itself
//! goes to the log.

use seriousx_signalling::SignallingError;

use crate::{live_session::LiveError, play::PlayError, session::SessionError};

/// Why the session that `error` ended failed, for the picker to show.
pub(crate) fn reason(error: &PlayError) -> &'static str {
    match error {
        PlayError::Live(LiveError::Session(SessionError::NotReady(
            SignallingError::SessionTimedOut { .. },
        ))) => "The session did not become ready in time.",
        PlayError::Live(LiveError::Session(SessionError::NotReady(_))) => {
            "The session did not become ready."
        }
        PlayError::Live(LiveError::Session(_)) => "The session could not be started.",
        PlayError::Transport(_) | PlayError::Live(LiveError::Transport(_)) => {
            "The connection to the console failed."
        }
        PlayError::Live(LiveError::Signalling(_)) => "The streaming service did not answer.",
        PlayError::Live(LiveError::NoCandidate) => {
            "The console gave no network address that the client can use."
        }
        PlayError::Stream(_) | PlayError::Live(LiveError::Frames(_)) => {
            "The video could not be shown."
        }
        _ => "The session failed.",
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use seriousx_core::{RenderError, TransportError};

    use super::*;
    use crate::play::StreamFault;

    fn live(error: LiveError<StreamFault>) -> PlayError {
        PlayError::Live(error)
    }

    #[test]
    fn a_session_that_did_not_start_says_so() {
        assert_eq!(
            reason(&live(LiveError::Session(SessionError::NotReady(
                SignallingError::SessionTimedOut {
                    timeout: Duration::from_secs(60),
                    last_state: "Provisioning".to_owned(),
                }
            )))),
            "The session did not become ready in time."
        );
        assert_eq!(
            reason(&live(LiveError::Session(SessionError::NotReady(
                SignallingError::SessionFailed {
                    code: None,
                    message: None,
                }
            )))),
            "The session did not become ready."
        );
        assert_eq!(
            reason(&live(LiveError::Session(SessionError::ConsoleNotFound))),
            "The session could not be started."
        );
    }

    #[test]
    fn a_lost_connection_says_so() {
        let failed = || TransportError::Connection("closed".to_owned());

        assert_eq!(
            reason(&live(LiveError::Transport(failed()))),
            "The connection to the console failed."
        );
        assert_eq!(
            reason(&PlayError::Transport(failed())),
            "The connection to the console failed."
        );
    }

    #[test]
    fn the_service_the_address_and_the_video_each_say_so() {
        assert_eq!(
            reason(&live(LiveError::Signalling(
                SignallingError::NoDefaultRegion
            ))),
            "The streaming service did not answer."
        );
        assert_eq!(
            reason(&live(LiveError::NoCandidate)),
            "The console gave no network address that the client can use."
        );
        assert_eq!(
            reason(&live(LiveError::Frames(StreamFault::Render(
                RenderError::GpuFrameNotAccepted
            )))),
            "The video could not be shown."
        );
        assert_eq!(reason(&PlayError::StreamThreadLost), "The session failed.");
    }
}
