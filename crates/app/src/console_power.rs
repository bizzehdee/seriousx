//! Turning a console off through Xbox Live's console command service
//! (#211, [record](../../../docs/decisions/console-power.md)), with the
//! request that `console_command` sends.

use std::time::{Duration, Instant};

use crate::{
    console_command::{CommandError, ConsoleCommands},
    screens::ConsoleEntry,
};
use seriousx_auth::XboxToken;

/// The state that the streaming service gives for a console that is on.
pub(crate) const POWERED_ON: &str = "On";

/// How long a console that was asked to turn off is shown as turning off.
/// The service was seen to go on reporting "On" for some minutes (#228).
const TURNING_OFF_FOR: Duration = Duration::from_secs(5 * 60);

/// What became of "Turn off" on a console, as far as the service's reports
/// tell (#228).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum TurnOff {
    /// It was not asked, or its state changed since.
    #[default]
    NotAsked,
    /// It was asked, and the service does not report a change yet.
    Waiting,
    /// It was asked long ago, and the service still reports it as on.
    StillOn,
}

/// The consoles that were asked to turn off and that the service has not
/// reported in another state since (#228).
#[derive(Debug, Default)]
pub(crate) struct AskedToTurnOff(Vec<(String, Instant)>);

impl AskedToTurnOff {
    /// The console `server_id` was asked at `now`.
    pub(crate) fn asked(&mut self, server_id: &str, now: Instant) {
        self.forget(server_id);
        self.0.push((server_id.to_owned(), now));
    }

    /// The user wants the console `server_id` on again.
    pub(crate) fn forget(&mut self, server_id: &str) {
        self.0.retain(|(asked, _)| asked != server_id);
    }

    /// Says on each of `entries`, newly listed at `now`, what became of
    /// "Turn off", and forgets those that are no longer on.
    pub(crate) fn mark(&mut self, entries: &mut [ConsoleEntry], now: Instant) {
        for entry in entries {
            if entry.power_state != POWERED_ON {
                self.forget(&entry.server_id);
            }
            let asked = self.0.iter().find(|(asked, _)| *asked == entry.server_id);
            entry.turn_off = match asked {
                None => TurnOff::NotAsked,
                Some((_, at)) if now.duration_since(*at) < TURNING_OFF_FOR => TurnOff::Waiting,
                Some(_) => TurnOff::StillOn,
            };
        }
    }
}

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

    fn listed(name: &str, power_state: &str) -> ConsoleEntry {
        ConsoleEntry {
            name: name.to_owned(),
            server_id: format!("{name}-id"),
            console_type: "XboxSeriesX".to_owned(),
            power_state: power_state.to_owned(),
            turn_off: TurnOff::NotAsked,
        }
    }

    /// What `asked` says of Den, listed in `power_state` at `now`.
    fn den(asked: &mut AskedToTurnOff, power_state: &str, now: Instant) -> TurnOff {
        let mut entries = [listed("Den", power_state)];
        asked.mark(&mut entries, now);
        entries[0].turn_off
    }

    #[test]
    fn a_console_asked_to_turn_off_waits_and_then_is_still_on() {
        let start = Instant::now();
        let mut asked = AskedToTurnOff::default();
        asked.asked("Den-id", start);

        assert_eq!(den(&mut asked, "On", start), TurnOff::Waiting);
        let late = start + TURNING_OFF_FOR;
        let before = late.checked_sub(Duration::from_secs(1)).unwrap();
        assert_eq!(den(&mut asked, "On", before), TurnOff::Waiting);
        assert_eq!(den(&mut asked, "On", late), TurnOff::StillOn);

        asked.asked("Den-id", late);
        assert_eq!(den(&mut asked, "On", late), TurnOff::Waiting);
    }

    #[test]
    fn another_state_ends_the_wait_for_good() {
        let start = Instant::now();
        for after in [Duration::ZERO, TURNING_OFF_FOR] {
            let mut asked = AskedToTurnOff::default();
            asked.asked("Den-id", start);
            let now = start + after;

            assert_eq!(den(&mut asked, "ConnectedStandby", now), TurnOff::NotAsked);
            assert_eq!(den(&mut asked, "On", now), TurnOff::NotAsked);
        }
    }

    #[test]
    fn a_session_on_the_console_ends_the_wait() {
        let start = Instant::now();
        let mut asked = AskedToTurnOff::default();
        asked.asked("Den-id", start);
        asked.forget("Den-id");
        assert_eq!(den(&mut asked, "On", start), TurnOff::NotAsked);
    }

    #[test]
    fn only_the_console_that_was_asked_is_marked() {
        let start = Instant::now();
        let mut asked = AskedToTurnOff::default();
        asked.asked("Den-id", start);
        let mut entries = [listed("Loft", "On"), listed("Den", "On")];
        asked.mark(&mut entries, start);
        assert_eq!(
            entries.map(|entry| entry.turn_off),
            [TurnOff::NotAsked, TurnOff::Waiting]
        );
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
