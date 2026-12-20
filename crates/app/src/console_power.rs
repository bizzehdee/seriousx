//! Turning a console off through Xbox Live's console command service
//! (#211, [record](../../../docs/decisions/console-power.md)), with the
//! request that `console_command` sends.

use crate::console_command::{CommandError, ConsoleCommands};
use seriousx_auth::XboxToken;

impl CommandError {
    /// The line that the console picker shows when the console did not
    /// turn off for this reason.
    pub(crate) fn turn_off_line(self) -> &'static str {
        match self {
            Self::RemoteOff => {
                "The console did not turn off: its remote features are off. Turn them on in its settings, under Devices & connections, Remote features."
            }
            Self::NotFound => {
                "The console did not turn off: Xbox Live does not know it as one of the account's consoles."
            }
            Self::NotPaired => "The console did not turn off: it is not paired with the account.",
            Self::Refused => "The console did not turn off: Xbox Live refused the request.",
            Self::Unreachable => "The console did not turn off: Xbox Live could not be reached.",
            Self::NoToken => "The console did not turn off: the sign-in could not be used.",
        }
    }
}

/// The line that the console picker shows once a console was asked to
/// turn off.
pub(crate) const ASKED: &str = "The console was asked to turn off.";

/// Asks the console `server_id`, as the streaming service lists it, to
/// turn off, with `token`, a token for the Xbox web API.
pub(crate) async fn turn_off(
    commands: &ConsoleCommands,
    token: &XboxToken,
    server_id: &str,
) -> Result<(), CommandError> {
    commands
        .send(token, server_id, "Power", "TurnOff", serde_json::json!([]))
        .await
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::{
        Mock, MockServer, Request, ResponseTemplate,
        matchers::{header, method, path},
    };

    use super::*;
    use crate::console_command::{
        COMMANDS_PATH as PATH,
        tests::{SERVER_ID, commands, token},
    };

    const CONTRACT_HEADER: &str = "x-xbl-contract-version";
    const SKILL_HEADER: &str = "skillplatform";

    fn answer(code: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({
            "status": { "errorCode": code, "errorMessage": null },
            "opId": "op",
            "destination": { "id": SERVER_ID, "powerState": "On" }
        }))
    }

    async fn turn_off_with(reply: ResponseTemplate) -> Result<(), CommandError> {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(PATH))
            .respond_with(reply)
            .mount(&server)
            .await;
        turn_off(&commands(&server), &token(), SERVER_ID).await
    }

    #[tokio::test]
    async fn the_request_has_the_headers_and_the_body_of_a_power_command() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(PATH))
            .and(header(CONTRACT_HEADER, "4"))
            .and(header(SKILL_HEADER, "RemoteManagement"))
            .and(header("authorization", "XBL3.0 x=1234567890;web-token"))
            .and(header("content-type", "application/json"))
            .respond_with(answer("OK"))
            .expect(1)
            .mount(&server)
            .await;

        let outcome = turn_off(&commands(&server), &token(), SERVER_ID).await;

        assert_eq!(outcome, Ok(()));
        let requests: Vec<Request> = server.received_requests().await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(body["destination"], "Xbox");
        assert_eq!(body["type"], "Power");
        assert_eq!(body["command"], "TurnOff");
        assert_eq!(body["sourceId"], "com.microsoft.smartglass");
        assert_eq!(body["parameters"], json!([]));
        assert_eq!(body["linkedXboxId"], SERVER_ID);
        let session = body["sessionId"].as_str().unwrap();
        assert_eq!(uuid::Uuid::parse_str(session).unwrap().get_version_num(), 4);
    }

    #[tokio::test]
    async fn each_error_code_gives_its_reason() {
        for (code, error) in [
            ("RemoteManagementDisabled", CommandError::RemoteOff),
            ("CurrentConsoleNotFound", CommandError::NotFound),
            ("XboxDataNotFound", CommandError::NotFound),
            ("XboxNotPaired", CommandError::NotPaired),
            ("SomethingNew", CommandError::Refused),
        ] {
            assert_eq!(turn_off_with(answer(code)).await, Err(error), "{code}");
        }
    }

    #[tokio::test]
    async fn a_status_that_is_not_a_success_or_an_unread_answer_is_refused() {
        assert_eq!(
            turn_off_with(ResponseTemplate::new(500)).await,
            Err(CommandError::Refused)
        );
        assert_eq!(
            turn_off_with(ResponseTemplate::new(200).set_body_string("not json")).await,
            Err(CommandError::Refused)
        );
    }

    #[tokio::test]
    async fn a_service_that_cannot_be_reached_is_its_own_reason() {
        // A loopback port that was free a moment ago: nothing listens on
        // it. A dropped `MockServer` would still answer, from wiremock's
        // pool.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let commands = ConsoleCommands::new()
            .unwrap()
            .with_base_url(&format!("http://127.0.0.1:{port}"))
            .unwrap();

        assert_eq!(
            turn_off(&commands, &token(), SERVER_ID).await,
            Err(CommandError::Unreachable)
        );
    }
}
