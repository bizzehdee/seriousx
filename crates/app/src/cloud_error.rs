//! The reason, in one plain sentence, that a session of a cloud game did not
//! start (#235). It names no address or game: the error itself goes to the
//! log.

use std::borrow::Cow;

use seriousx_auth::{AuthError, Service};
use seriousx_signalling::SignallingError;

use crate::{
    cloud_library::CloudLibraryError, live_session::LiveError, play::PlayError,
    session::SessionError, session_end, text,
};

/// Why the cloud session that `error` ended failed.
///
/// The service's codes for an account without playtime and for a game that
/// is not available are not known
/// (`docs/decisions/cloud-gaming.md`), so a code is shown as it is.
pub(crate) fn cloud_line(error: &PlayError) -> Cow<'static, str> {
    let signalling = match error {
        PlayError::Live(LiveError::Session(
            SessionError::Start(error) | SessionError::NotReady(error),
        ))
        | PlayError::Live(LiveError::Signalling(error)) => error,
        // What this computer cannot do is the same for a console.
        PlayError::Stream(_) | PlayError::Live(LiveError::Frames(_)) => {
            return session_end::reason(error).into();
        }
        _ => return text::cloud_failed().into(),
    };
    service_line(signalling)
}

/// Why a request to Xbox Cloud Gaming that failed with `error` did.
pub(crate) fn service_line(error: &SignallingError) -> Cow<'static, str> {
    match error {
        SignallingError::QueueTimedOut { .. } => text::cloud_no_server().into(),
        error if is_not_offered(error) => text::cloud_not_offered().into(),
        error if is_unreachable(error) => text::cloud_unreachable().into(),
        SignallingError::Auth(AuthError::UnexpectedStatus { status, .. }) => {
            text::cloud_failed_code(format!("HTTP {status}")).into()
        }
        SignallingError::SessionFailed {
            code: Some(code), ..
        } => text::cloud_failed_code(code).into(),
        _ => text::cloud_failed().into(),
    }
}

/// Whether `error` says that the account has no cloud gaming. The free games
/// are asked for only when the rest was refused.
fn is_not_offered(error: &SignallingError) -> bool {
    matches!(
        error,
        SignallingError::Auth(AuthError::UnexpectedStatus {
            service: Service::XcloudFreeStreaming,
            status: 400 | 402..=428 | 430..=499,
        })
    )
}

fn is_unreachable(error: &SignallingError) -> bool {
    matches!(
        error,
        SignallingError::Auth(
            AuthError::Transport { .. }
                | AuthError::UnexpectedStatus {
                    status: 500..=599,
                    ..
                }
        )
    )
}

/// The library's line when the cloud's games could not be listed for
/// `error` (#237): none for an account without cloud gaming, which misses
/// nothing.
pub(crate) fn list_line(error: &CloudLibraryError) -> Option<&'static str> {
    match error {
        CloudLibraryError::List(error) if is_not_offered(error) => None,
        CloudLibraryError::List(error) if is_unreachable(error) => Some(text::cloud_unreachable()),
        _ => Some(text::library_cloud_not_listed()),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use seriousx_core::{RenderError, TransportError};

    use super::*;
    use crate::play::StreamFault;

    fn not_ready(error: SignallingError) -> PlayError {
        PlayError::Live(LiveError::Session(SessionError::NotReady(error)))
    }

    fn status(service: Service, status: u16) -> PlayError {
        PlayError::Live(LiveError::Session(SessionError::Start(
            AuthError::UnexpectedStatus { service, status }.into(),
        )))
    }

    #[test]
    fn an_account_that_both_offerings_refuse_has_no_cloud_gaming() {
        assert_eq!(
            cloud_line(&status(Service::XcloudFreeStreaming, 403)),
            "This account has no cloud gaming, or it is not offered in your region."
        );
        // Neither says anything about the account.
        for (other, line) in [
            (401, "The cloud session could not start (HTTP 401)."),
            (429, "The cloud session could not start (HTTP 429)."),
        ] {
            assert_eq!(
                cloud_line(&status(Service::XcloudFreeStreaming, other)),
                line
            );
        }
    }

    #[test]
    fn the_library_says_why_the_cloud_games_are_missing_only_when_some_are() {
        let failed = |service, status| {
            CloudLibraryError::List(AuthError::UnexpectedStatus { service, status }.into())
        };
        assert_eq!(list_line(&failed(Service::XcloudFreeStreaming, 403)), None);
        assert_eq!(
            list_line(&failed(Service::XcloudStreaming, 503)),
            Some("Xbox Cloud Gaming could not be reached.")
        );
        assert_eq!(
            list_line(&failed(Service::XcloudStreaming, 404)),
            Some("The cloud games could not be listed.")
        );
    }

    #[test]
    fn the_queue_and_the_service_each_have_their_line() {
        assert_eq!(
            cloud_line(&not_ready(SignallingError::QueueTimedOut {
                limit: Duration::from_secs(3600)
            })),
            "No server was free within an hour. Try again later."
        );
        assert_eq!(
            cloud_line(&status(Service::XcloudStreaming, 503)),
            "Xbox Cloud Gaming could not be reached."
        );
    }

    #[test]
    fn any_other_failure_names_the_code_when_there_is_one() {
        let failed = |code: Option<&str>| {
            not_ready(SignallingError::SessionFailed {
                code: code.map(str::to_owned),
                message: None,
            })
        };
        assert_eq!(
            cloud_line(&failed(Some("MadeUpCode"))),
            "The cloud session could not start (MadeUpCode)."
        );
        assert_eq!(
            cloud_line(&failed(None)),
            "The cloud session could not start."
        );
        assert_eq!(
            cloud_line(&status(Service::XcloudStreaming, 404)),
            "The cloud session could not start (HTTP 404)."
        );
        assert_eq!(
            cloud_line(&PlayError::Transport(TransportError::Connection(
                "closed".to_owned()
            ))),
            "The cloud session could not start."
        );
    }

    #[test]
    fn a_video_that_cannot_be_shown_says_so() {
        assert_eq!(
            cloud_line(&PlayError::Live(LiveError::Frames(StreamFault::Render(
                RenderError::GpuFrameNotAccepted
            )))),
            "The video could not be shown."
        );
    }
}
