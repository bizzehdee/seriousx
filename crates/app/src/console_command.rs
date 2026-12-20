//! Xbox Live's console command service: the requests shared by turning a
//! console off (#211, [record](../../../docs/decisions/console-power.md))
//! and the library (#212, [record](../../../docs/decisions/library.md)).
//! The requests are the ones most of the records' sources send.
//!
//! Nothing of a request or its answer is logged beyond the outcome's kind:
//! they name the console, the user and what the user plays.

use reqwest::{RequestBuilder, header::AUTHORIZATION};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use seriousx_auth::{AuthError, Endpoints, Http, Service, XboxToken};

const SERVICE: Service = Service::XboxConsoleCommands;
pub(crate) const COMMANDS_PATH: &str = "/commands";
const CONTRACT_HEADER: &str = "x-xbl-contract-version";
const CONTRACT_VERSION: &str = "4";
const SKILL_HEADER: &str = "skillplatform";
const SKILL: &str = "RemoteManagement";
/// The source that the sources name for a command from a companion app.
const SOURCE_ID: &str = "com.microsoft.smartglass";

/// Why the service did not do what it was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandError {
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

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::RemoteOff => {
                "the console's remote features are off; turn them on in its settings, under Devices & connections, Remote features"
            }
            Self::NotFound => "Xbox Live does not know the console as one of the account's consoles",
            Self::NotPaired => "the console is not paired with the account",
            Self::Refused => "Xbox Live refused the request",
            Self::Unreachable => "Xbox Live could not be reached",
            Self::NoToken => "the sign-in could not be used",
        })
    }
}

/// The status that every answer carries.
#[derive(Deserialize)]
struct Answer {
    status: Status,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    error_code: String,
}

/// Sends commands to consoles and reads their lists.
pub(crate) struct ConsoleCommands {
    http: Http,
    endpoints: Endpoints,
}

impl ConsoleCommands {
    /// A client for the production service.
    pub(crate) fn new() -> Result<Self, AuthError> {
        Ok(Self {
            http: Http::new()?,
            endpoints: Endpoints::production(),
        })
    }

    /// Sends every request to `base_url`, for a test's local server.
    #[cfg(test)]
    pub(crate) fn with_base_url(
        mut self,
        base_url: &str,
    ) -> Result<Self, seriousx_auth::InvalidEndpoint> {
        self.endpoints = self.endpoints.with_base_url(SERVICE, base_url)?;
        Ok(self)
    }

    /// Sends the command `kind`/`command` with `parameters` to the console
    /// `server_id`, as the streaming service lists it, with `token`, a
    /// token for the Xbox web API.
    pub(crate) async fn send(
        &self,
        token: &XboxToken,
        server_id: &str,
        kind: &'static str,
        command: &'static str,
        parameters: Value,
    ) -> Result<(), CommandError> {
        let body = json!({
            "destination": "Xbox",
            "type": kind,
            "command": command,
            "sessionId": uuid::Uuid::new_v4().to_string(),
            "sourceId": SOURCE_ID,
            "parameters": parameters,
            "linkedXboxId": server_id,
        });
        let request = self
            .http
            .post(self.endpoints.url(SERVICE, COMMANDS_PATH))
            .json(&body);
        let answer: Answer = self.exchange(token, request, command).await?;
        let outcome = outcome(&answer.status.error_code);
        // The code is one of the service's names, never the user's data.
        tracing::info!(command, code = %answer.status.error_code, "the console command service answered");
        outcome
    }

    /// The list `name` of the console `server_id`, read as `T`, which
    /// holds the answer's `result`.
    pub(crate) async fn list<T: DeserializeOwned>(
        &self,
        token: &XboxToken,
        server_id: &str,
        name: &'static str,
    ) -> Result<T, CommandError> {
        let mut url = self.endpoints.url(SERVICE, &format!("/lists/{name}"));
        url.query_pairs_mut().append_pair("deviceId", server_id);
        let request = self.http.get(url);
        let answer: Value = self.exchange(token, request, name).await?;
        let code = serde_json::from_value::<Answer>(answer.clone())
            .map(|answer| answer.status.error_code)
            .map_err(|error| {
                tracing::info!(name, %error, "the console command service gave a list that was not read");
                CommandError::Refused
            })?;
        tracing::info!(name, code = %code, "the console command service answered");
        outcome(&code)?;
        serde_json::from_value(answer).map_err(|error| {
            tracing::info!(name, %error, "the console command service gave a list that was not read");
            CommandError::Refused
        })
    }

    /// Sends `request` with the service's headers and reads its answer;
    /// `what` names the command or list in the log.
    async fn exchange<T: DeserializeOwned>(
        &self,
        token: &XboxToken,
        request: RequestBuilder,
        what: &'static str,
    ) -> Result<T, CommandError> {
        let request = request
            .header(CONTRACT_HEADER, CONTRACT_VERSION)
            .header(SKILL_HEADER, SKILL)
            .header(
                AUTHORIZATION,
                format!("XBL3.0 x={};{}", token.user_hash, token.token.expose()),
            );
        let reply = self.http.send(SERVICE, request).await.map_err(|error| {
            tracing::info!(what, %error, "the console command service could not be asked");
            CommandError::Unreachable
        })?;
        let status = reply.status.as_u16();
        if !reply.status.is_success() {
            tracing::info!(what, status, "the console command service refused");
            return Err(CommandError::Refused);
        }
        reply.json::<T>().map_err(|error| {
            tracing::info!(what, %error, "the console command service gave an answer that was not read");
            CommandError::Refused
        })
    }
}

/// The outcome that the service's error code `code` stands for.
fn outcome(code: &str) -> Result<(), CommandError> {
    match code {
        "OK" => Ok(()),
        "RemoteManagementDisabled" => Err(CommandError::RemoteOff),
        "CurrentConsoleNotFound" | "XboxDataNotFound" => Err(CommandError::NotFound),
        "XboxNotPaired" => Err(CommandError::NotPaired),
        _ => Err(CommandError::Refused),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::SystemTime;

    use seriousx_auth::Secret;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path, query_param},
    };

    use super::*;

    pub(crate) const SERVER_ID: &str = "F4000000000000AA";

    pub(crate) fn token() -> XboxToken {
        XboxToken {
            token: Secret::new("web-token".to_owned()).unwrap(),
            user_hash: "1234567890".to_owned(),
            xuid: None,
            not_after: SystemTime::UNIX_EPOCH,
        }
    }

    pub(crate) fn commands(server: &MockServer) -> ConsoleCommands {
        ConsoleCommands::new()
            .unwrap()
            .with_base_url(&server.uri())
            .unwrap()
    }

    #[derive(Debug, Deserialize)]
    struct Names {
        result: Vec<String>,
    }

    #[tokio::test]
    async fn a_list_is_asked_for_the_console_with_the_headers() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/lists/things"))
            .and(query_param("deviceId", SERVER_ID))
            .and(header(CONTRACT_HEADER, "4"))
            .and(header(SKILL_HEADER, "RemoteManagement"))
            .and(header("authorization", "XBL3.0 x=1234567890;web-token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": { "errorCode": "OK", "errorMessage": null },
                "result": ["a", "b"],
            })))
            .expect(1)
            .mount(&server)
            .await;

        let names: Names = commands(&server)
            .list(&token(), SERVER_ID, "things")
            .await
            .unwrap();

        assert_eq!(names.result, ["a", "b"]);
    }

    #[tokio::test]
    async fn a_list_with_an_error_code_gives_its_reason() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": { "errorCode": "RemoteManagementDisabled", "errorMessage": null },
                "result": null,
            })))
            .mount(&server)
            .await;

        let names: Result<Names, _> = commands(&server).list(&token(), SERVER_ID, "things").await;

        assert_eq!(names.unwrap_err(), CommandError::RemoteOff);
    }

    #[tokio::test]
    async fn a_list_that_cannot_be_read_is_refused() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": { "errorCode": "OK", "errorMessage": null },
                "result": [1, 2],
            })))
            .mount(&server)
            .await;

        let names: Result<Names, _> = commands(&server).list(&token(), SERVER_ID, "things").await;

        assert_eq!(names.unwrap_err(), CommandError::Refused);
    }
}
