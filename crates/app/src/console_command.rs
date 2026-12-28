//! Xbox Live's console command service: the requests shared by turning a
//! console off (#211, [record](../../../docs/decisions/console-power.md))
//! and the library (#212, [record](../../../docs/decisions/library.md)).
//! The requests are the ones most of the records' sources send.
//!
//! Nothing of a request or its answer is logged beyond the outcome's kind:
//! they name the console, the user and what the user plays.

use std::time::Duration;

use reqwest::{RequestBuilder, header::AUTHORIZATION};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use seriousx_auth::{AuthError, Endpoints, Http, Service, XboxToken};

const SERVICE: Service = Service::XboxConsoleCommands;
pub(crate) const COMMANDS_PATH: &str = "/commands";
const CONTRACT_HEADER: &str = "x-xbl-contract-version";
const CONTRACT_VERSION: &str = "4";
/// The contract of what became of a command.
const OUTCOME_CONTRACT_VERSION: &str = "3";
/// How often, and how many times, the outcome of a command is asked for.
const OUTCOME_EVERY: Duration = Duration::from_secs(2);
const OUTCOME_TRIES: usize = 15;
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
#[serde(rename_all = "camelCase")]
struct Answer {
    status: Status,
    /// Names a command, to ask what became of it.
    #[serde(default)]
    op_id: Option<String>,
}

/// What became of the commands asked about (#252).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Outcomes {
    #[serde(default)]
    op_status_list: Vec<OperationStatus>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OperationStatus {
    /// Also false while the command is pending.
    #[serde(default)]
    succeeded: bool,
    /// None while the command is pending.
    xccs_error_code: Option<String>,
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
    /// token for the Xbox web API. Gives the ID that names the command, if
    /// any.
    pub(crate) async fn send(
        &self,
        token: &XboxToken,
        server_id: &str,
        kind: &'static str,
        command: &'static str,
        parameters: Value,
    ) -> Result<Option<String>, CommandError> {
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
        let answer: Answer = self
            .exchange(token, request, CONTRACT_VERSION, command)
            .await?;
        let outcome = outcome(&answer.status.error_code);
        // The code is one of the service's names, never the user's data.
        tracing::info!(command, code = %answer.status.error_code, "the console command service answered");
        outcome.map(|()| answer.op_id)
    }

    /// Sends the shell command `command` once, and gives whether the console
    /// did it. One whose outcome is not known in time counts as done: what
    /// the console lists tells the rest.
    pub(crate) async fn send_and_wait(
        &self,
        token: &XboxToken,
        server_id: &str,
        command: &'static str,
        parameters: Value,
    ) -> Result<(), CommandError> {
        let operation = self
            .send(token, server_id, "Shell", command, parameters)
            .await?;
        let Some(operation) = operation else {
            return Ok(());
        };
        for _ in 0..OUTCOME_TRIES {
            // An outcome that cannot be had is no reason to send it again.
            if let Ok(Some(outcome)) = self.outcome_of(token, server_id, &operation).await {
                return outcome;
            }
            tokio::time::sleep(OUTCOME_EVERY).await;
        }
        Ok(())
    }

    /// What became of the command `operation` that was sent to the console
    /// `server_id`; none while the console has not said.
    async fn outcome_of(
        &self,
        token: &XboxToken,
        server_id: &str,
        operation: &str,
    ) -> Result<Option<Result<(), CommandError>>, CommandError> {
        let request = self
            .http
            .get(self.endpoints.url(SERVICE, "/opStatus"))
            .header("x-xbl-opId", operation)
            .header("x-xbl-deviceId", server_id);
        let answer: Outcomes = self
            .exchange(token, request, OUTCOME_CONTRACT_VERSION, "opStatus")
            .await?;
        let Some(status) = answer.op_status_list.first() else {
            return Ok(None);
        };
        let outcome = match status.xccs_error_code.as_deref() {
            _ if status.succeeded => Ok(()),
            None => return Ok(None),
            // It did not succeed, whatever the code says.
            Some(code) => outcome(code).and(Err(CommandError::Refused)),
        };
        tracing::info!(succeeded = outcome.is_ok(), "the console did a command");
        Ok(Some(outcome))
    }

    /// The installs of the console `server_id`, read as `T`.
    pub(crate) async fn install_events<T: DeserializeOwned>(
        &self,
        token: &XboxToken,
        server_id: &str,
    ) -> Result<T, CommandError> {
        let path = format!("/consoles/{server_id}/installEvents");
        let request = self.http.get(self.endpoints.url(SERVICE, &path));
        self.exchange(token, request, CONTRACT_VERSION, "installEvents")
            .await
    }

    /// The list `name` of the console `server_id`, read as `T`, which
    /// holds the answer's `result`.
    pub(crate) async fn list<T: DeserializeOwned>(
        &self,
        token: &XboxToken,
        server_id: &str,
        name: &'static str,
    ) -> Result<T, CommandError> {
        self.list_of(token, name, ("deviceId", server_id)).await
    }

    /// The list `name`, asked for with `query`, read as `T`.
    pub(crate) async fn list_of<T: DeserializeOwned>(
        &self,
        token: &XboxToken,
        name: &'static str,
        query: (&str, &str),
    ) -> Result<T, CommandError> {
        let mut url = self.endpoints.url(SERVICE, &format!("/lists/{name}"));
        url.query_pairs_mut().append_pair(query.0, query.1);
        let request = self.http.get(url);
        let answer: Value = self
            .exchange(token, request, CONTRACT_VERSION, name)
            .await?;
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

    /// Sends `request` with the service's headers, for this version of its
    /// contract, and reads its answer;
    /// `what` names the command or list in the log.
    async fn exchange<T: DeserializeOwned>(
        &self,
        token: &XboxToken,
        request: RequestBuilder,
        contract: &'static str,
        what: &'static str,
    ) -> Result<T, CommandError> {
        let request = request
            .header(CONTRACT_HEADER, contract)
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
            gamertag: None,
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
