//! The reason, in one plain sentence, that a session started from the UI
//! ended. The sentence names no console, address or code: the error itself
//! goes to the log.

use std::borrow::Cow;

use seriousx_signalling::SignallingError;

use crate::{
    cloud_error::cloud_line,
    live_session::{Ending, LiveError},
    play::PlayError,
    session::SessionError,
    text,
};

/// The picker's line for a session that ended without an error as
/// `ending`: none when the user ended it.
pub(crate) fn after_stream(ending: Ending) -> Option<&'static str> {
    match ending {
        Ending::Stopped => None,
        Ending::ByService => Some(text::end_by_service()),
        Ending::ConnectionLost => Some(text::end_connection_lost()),
    }
}

/// [`after_stream`] for a session in the cloud (#237).
pub(crate) fn after_cloud_stream(ending: Ending) -> Option<&'static str> {
    match ending {
        Ending::ConnectionLost => Some(text::end_cloud_connection_lost()),
        Ending::Stopped | Ending::ByService => after_stream(ending),
    }
}

/// The picker's line for a session, on a console or in the cloud, that
/// `error` ended.
pub(crate) fn line(error: &PlayError) -> Cow<'static, str> {
    match error {
        PlayError::Cloud(error) => cloud_line(error),
        error => reason(error).into(),
    }
}

/// The service's code when it could not reach the console, for example
/// one asleep that did not wake (`.learnings/session-start-wns-error.md`).
const WNS_ERROR: &str = "WNSError";

/// The code and the message that the streaming service gave when it
/// reported that the session failed, for the log: neither holds an address
/// or an ID.
pub(crate) fn service_reason(error: &PlayError) -> Option<(Option<&str>, Option<&str>)> {
    match error {
        PlayError::Cloud(error) => service_reason(error),
        PlayError::Live(LiveError::Session(SessionError::NotReady(
            SignallingError::SessionFailed { code, message },
        ))) => Some((code.as_deref(), message.as_deref())),
        _ => None,
    }
}

/// Why the session that `error` ended failed, for the picker to show.
pub(crate) fn reason(error: &PlayError) -> &'static str {
    match error {
        PlayError::Live(LiveError::Session(SessionError::NotReady(
            SignallingError::SessionTimedOut { .. },
        ))) => text::end_timed_out(),
        PlayError::Live(LiveError::Session(SessionError::NotReady(
            SignallingError::SessionFailed {
                code: Some(code), ..
            },
        ))) if code == WNS_ERROR => text::end_unreachable(),
        PlayError::Live(LiveError::Session(SessionError::NotReady(_))) => text::end_not_ready(),
        PlayError::Live(LiveError::Session(_)) => text::end_not_started(),
        PlayError::Transport(_) | PlayError::Live(LiveError::Transport(_)) => {
            text::end_connection_failed()
        }
        PlayError::Live(LiveError::Signalling(_)) => text::end_no_answer(),
        PlayError::Live(LiveError::NoCandidate) => text::end_no_address(),
        PlayError::Stream(_) | PlayError::Live(LiveError::Frames(_)) => text::end_no_video(),
        _ => text::end_other(),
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
            reason(&live(LiveError::Session(SessionError::NotReady(
                SignallingError::SessionFailed {
                    code: Some("WNSError".to_owned()),
                    message: Some("Send command failed".to_owned()),
                }
            )))),
            text::end_unreachable()
        );
        assert_eq!(
            service_reason(&live(LiveError::Session(SessionError::NotReady(
                SignallingError::SessionFailed {
                    code: Some("WNSError".to_owned()),
                    message: Some("Send command failed".to_owned()),
                }
            )))),
            Some((Some("WNSError"), Some("Send command failed")))
        );
        assert_eq!(
            service_reason(&live(LiveError::Session(SessionError::ConsoleNotFound))),
            None
        );
        assert_eq!(
            reason(&live(LiveError::Session(SessionError::NotReady(
                SignallingError::SessionFailed {
                    code: Some("OtherError".to_owned()),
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

    #[test]
    fn a_session_ended_by_the_user_has_no_line_and_any_other_has_one() {
        assert_eq!(after_stream(Ending::Stopped), None);
        assert_eq!(
            after_stream(Ending::ByService),
            Some("The streaming service ended the session.")
        );
        assert_eq!(
            after_stream(Ending::ConnectionLost),
            Some("The connection to the console was lost.")
        );
    }
}
