//! Turning a console off through Xbox Live's console command service
//! (#211, [record](../../../docs/decisions/console-power.md)). The request
//! is the one most of the record's sources send.
//!
//! Nothing of a request or its answer is logged beyond the outcome's kind:
//! they name the console and the user.

use reqwest::header::AUTHORIZATION;
use serde::Deserialize;
use serde_json::json;
use seriousx_auth::{AuthError, Endpoints, Http, Service, XboxToken};

const SERVICE: Service = Service::XboxConsoleCommands;
const PATH: &str = "/commands";
const CONTRACT_HEADER: &str = "x-xbl-contract-version";
const CONTRACT_VERSION: &str = "4";
const SKILL_HEADER: &str = "skillplatform";
const SKILL: &str = "RemoteManagement";
/// The source that the sources name for a command from a companion app.
const SOURCE_ID: &str = "com.microsoft.smartglass";

/// Why a console was not turned off. Each has the line the picker shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PowerError {
    /// The console's remote features are off.
    RemoteOff,
    /// Xbox Live does not know the console as one of the account's.
    NotFound,
    /// The console is not paired with the account.
    NotPaired,
    /// Any other answer.
    Refused,
    /// Xbox Live could not be reached.
    Unreachable,
    /// No token for the request.
    NoToken,
}

impl PowerError {
    /// The line that the console picker shows.
    pub(crate) fn line(self) -> &'static str {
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

/// The part of an answer that is read.
#[derive(Deserialize)]
struct Answer {
    status: Status,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    error_code: String,
}

/// Sends power commands to consoles.
pub(crate) struct ConsolePower {
    http: Http,
    endpoints: Endpoints,
}

impl ConsolePower {
    /// A client for the production service.
    pub(crate) fn new() -> Result<Self, AuthError> {
        Ok(Self {
            http: Http::new()?,
            endpoints: Endpoints::production(),
        })
    }

    /// Sends every request to `base_url`, for a test's local server.
    #[cfg(test)]
    fn with_base_url(mut self, base_url: &str) -> Result<Self, seriousx_auth::InvalidEndpoint> {
        self.endpoints = self.endpoints.with_base_url(SERVICE, base_url)?;
        Ok(self)
    }

    /// Asks the console `server_id`, as the streaming service lists it, to
    /// turn off, with `token`, a token for the Xbox web API.
    pub(crate) async fn turn_off(
        &self,
        token: &XboxToken,
        server_id: &str,
    ) -> Result<(), PowerError> {
        let body = json!({
            "destination": "Xbox",
            "type": "Power",
            "command": "TurnOff",
            "sessionId": uuid::Uuid::new_v4().to_string(),
            "sourceId": SOURCE_ID,
            "parameters": [],
            "linkedXboxId": server_id,
        });
        let request = self
            .http
            .post(self.endpoints.url(SERVICE, PATH))
            .header(CONTRACT_HEADER, CONTRACT_VERSION)
            .header(SKILL_HEADER, SKILL)
            .header(
                AUTHORIZATION,
                format!("XBL3.0 x={};{}", token.user_hash, token.token.expose()),
            )
            .json(&body);
        let reply = self.http.send(SERVICE, request).await.map_err(|error| {
            tracing::info!(%error, "the console command service could not be asked");
            PowerError::Unreachable
        })?;
        let status = reply.status.as_u16();
        if !reply.status.is_success() {
            tracing::info!(
                status,
                "the console command service refused to turn the console off"
            );
            return Err(PowerError::Refused);
        }
        let code = match reply.json::<Answer>() {
            Ok(answer) => answer.status.error_code,
            Err(error) => {
                tracing::info!(%error, "the console command service gave an answer that was not read");
                return Err(PowerError::Refused);
            }
        };
        let outcome = match code.as_str() {
            "OK" => Ok(()),
            "RemoteManagementDisabled" => Err(PowerError::RemoteOff),
            "CurrentConsoleNotFound" | "XboxDataNotFound" => Err(PowerError::NotFound),
            "XboxNotPaired" => Err(PowerError::NotPaired),
            _ => Err(PowerError::Refused),
        };
        // The code is one of the service's names, never the user's data.
        tracing::info!(status, code = %code, "the console was asked to turn off");
        outcome
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use seriousx_auth::Secret;
    use wiremock::{
        Mock, MockServer, Request, ResponseTemplate,
        matchers::{header, method, path},
    };

    use super::*;

    const SERVER_ID: &str = "F4000000000000AA";

    fn token() -> XboxToken {
        XboxToken {
            token: Secret::new("web-token".to_owned()).unwrap(),
            user_hash: "1234567890".to_owned(),
            xuid: None,
            not_after: SystemTime::UNIX_EPOCH,
        }
    }

    fn answer(code: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({
            "status": { "errorCode": code, "errorMessage": null },
            "opId": "op",
            "destination": { "id": SERVER_ID, "powerState": "On" }
        }))
    }

    async fn power(server: &MockServer) -> ConsolePower {
        ConsolePower::new()
            .unwrap()
            .with_base_url(&server.uri())
            .unwrap()
    }

    async fn turn_off_with(reply: ResponseTemplate) -> Result<(), PowerError> {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(PATH))
            .respond_with(reply)
            .mount(&server)
            .await;
        power(&server).await.turn_off(&token(), SERVER_ID).await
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

        let outcome = power(&server).await.turn_off(&token(), SERVER_ID).await;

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
            ("RemoteManagementDisabled", PowerError::RemoteOff),
            ("CurrentConsoleNotFound", PowerError::NotFound),
            ("XboxDataNotFound", PowerError::NotFound),
            ("XboxNotPaired", PowerError::NotPaired),
            ("SomethingNew", PowerError::Refused),
        ] {
            assert_eq!(turn_off_with(answer(code)).await, Err(error), "{code}");
        }
    }

    #[tokio::test]
    async fn a_status_that_is_not_a_success_or_an_unread_answer_is_refused() {
        assert_eq!(
            turn_off_with(ResponseTemplate::new(500)).await,
            Err(PowerError::Refused)
        );
        assert_eq!(
            turn_off_with(ResponseTemplate::new(200).set_body_string("not json")).await,
            Err(PowerError::Refused)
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
        let power = ConsolePower::new()
            .unwrap()
            .with_base_url(&format!("http://127.0.0.1:{port}"))
            .unwrap();

        assert_eq!(
            power.turn_off(&token(), SERVER_ID).await,
            Err(PowerError::Unreachable)
        );
    }
}
