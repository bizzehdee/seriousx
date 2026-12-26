//! Failures of the requests to the streaming service.

use std::time::Duration;

use seriousx_auth::AuthError;

/// A request to the streaming service failed.
///
/// No variant holds a response body, a request URL or a token.
#[derive(Debug, thiserror::Error)]
pub enum SignallingError {
    /// A token could not be obtained, or the HTTP exchange failed.
    #[error(transparent)]
    Auth(#[from] AuthError),
    /// The streaming token names no default region, so no address is known
    /// for the request.
    #[error("the streaming service named no default region")]
    NoDefaultRegion,
    /// The title ID of a cloud game has a form that no request may carry.
    #[error("the ID of the game is not one the client can use")]
    InvalidTitleId,
    /// A field of the response holds a value the client does not accept.
    #[error("the response from the streaming service holds a value that is not accepted: {field}")]
    InvalidField {
        /// The name of the field.
        field: &'static str,
    },
    /// The service reported that the session failed.
    #[error("the session failed{}", failure_reason(.code, .message))]
    SessionFailed {
        /// The error code of the service, when it sent one that can be shown.
        code: Option<String>,
        /// The message of the service, when it sent one that can be shown.
        message: Option<String>,
    },
    /// The session was not ready within the time limit.
    #[error(
        "the session was not ready after {} seconds; its last state was {last_state}",
        .timeout.as_secs()
    )]
    SessionTimedOut {
        /// The time limit.
        timeout: Duration,
        /// The last state that the service reported.
        last_state: String,
    },
    /// Xbox Cloud Gaming had no free server within the time that the client
    /// waits for one.
    #[error("no cloud server was free within {} minutes", .limit.as_secs() / 60)]
    QueueTimedOut {
        /// The time limit.
        limit: Duration,
    },
    /// The body of a request could not be written.
    #[error("a request to the streaming service could not be written")]
    InvalidRequest,
    /// The console sent no reply to an offer or to candidates within the
    /// time limit.
    #[error("the console sent no {what} within {} seconds", .timeout.as_secs())]
    ExchangeTimedOut {
        /// What the console was to send.
        what: &'static str,
        /// The time limit.
        timeout: Duration,
    },
}

fn failure_reason(code: &Option<String>, message: &Option<String>) -> String {
    match (code, message) {
        (Some(code), Some(message)) => format!(": {message} (code {code})"),
        (None, Some(message)) => format!(": {message}"),
        (Some(code), None) => format!(" with the code {code}"),
        (None, None) => ", and the service gave no reason".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed(code: Option<&str>, message: Option<&str>) -> String {
        SignallingError::SessionFailed {
            code: code.map(str::to_owned),
            message: message.map(str::to_owned),
        }
        .to_string()
    }

    #[test]
    fn a_failed_session_is_described_with_what_the_service_gave() {
        assert_eq!(
            failed(Some("ConsoleBusy"), Some("The console is in use.")),
            "the session failed: The console is in use. (code ConsoleBusy)"
        );
        assert_eq!(
            failed(None, Some("The console is in use.")),
            "the session failed: The console is in use."
        );
        assert_eq!(
            failed(Some("ConsoleBusy"), None),
            "the session failed with the code ConsoleBusy"
        );
        assert_eq!(
            failed(None, None),
            "the session failed, and the service gave no reason"
        );
    }

    #[test]
    fn a_time_limit_is_described_with_the_last_state() {
        let error = SignallingError::SessionTimedOut {
            timeout: Duration::from_secs(60),
            last_state: "Provisioning".to_owned(),
        };

        assert_eq!(
            error.to_string(),
            "the session was not ready after 60 seconds; its last state was Provisioning"
        );
    }
}
