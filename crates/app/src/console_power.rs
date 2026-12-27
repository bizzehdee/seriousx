//! Turning a console off and on through Xbox Live's console command service
//! (#211, #263, [record](../../../docs/decisions/console-power.md)), with the
//! request that `console_command` sends.

use std::time::{Duration, Instant};

use crate::{
    console_command::{CommandError, ConsoleCommands},
    screens::ConsoleEntry,
    text,
};
use seriousx_auth::XboxToken;

/// The state that the streaming service gives for a console that is on.
pub(crate) const POWERED_ON: &str = "On";

/// The state of a console that sleeps, and that Xbox Live can wake.
pub(crate) const STANDBY: &str = "ConnectedStandby";

/// How long a console that was asked to turn off is shown as turning off.
/// The service was seen to go on reporting "On" for some minutes (#228).
const TURNING_OFF_FOR: Duration = Duration::from_secs(5 * 60);
/// How long one that was asked to turn on is shown as turning on. The one
/// tried was on after 5 s (#263).
const TURNING_ON_FOR: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Power {
    On,
    Off,
}

/// What became of a request to turn a console on or off, as far as the
/// service's reports tell (#228, #263).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum PowerChange {
    /// It was not asked, or its state changed since.
    #[default]
    NotAsked,
    /// It was asked to turn off, and the service does not report a change
    /// yet.
    TurningOff,
    /// It was asked long ago, and the service still reports it as on.
    StillOn,
    TurningOn,
    StillInStandby,
}

struct Asked {
    server_id: String,
    power: Power,
    at: Instant,
}

/// The consoles that were asked to turn on or off and that the service has
/// not reported in another state since (#228).
#[derive(Default)]
pub(crate) struct PowerRequests(Vec<Asked>);

impl PowerRequests {
    /// The console `server_id` was asked to turn to `power` at `now`.
    pub(crate) fn asked(&mut self, server_id: &str, power: Power, now: Instant) {
        self.forget(server_id);
        self.0.push(Asked {
            server_id: server_id.to_owned(),
            power,
            at: now,
        });
    }

    /// The request to the console `server_id` failed, or a session starts
    /// on it.
    pub(crate) fn forget(&mut self, server_id: &str) {
        self.0.retain(|asked| asked.server_id != server_id);
    }

    /// Says on each of `entries`, as listed, what became at `now` of the
    /// request to it, and forgets the requests that changed its state.
    pub(crate) fn mark(&mut self, entries: &mut [ConsoleEntry], now: Instant) {
        for entry in entries {
            self.0.retain(|asked| {
                let before = match asked.power {
                    Power::On => STANDBY,
                    Power::Off => POWERED_ON,
                };
                asked.server_id != entry.server_id || entry.power_state == before
            });
            let mut requests = self.0.iter();
            let asked = requests.find(|asked| asked.server_id == entry.server_id);
            entry.change = asked.map_or(PowerChange::NotAsked, |asked| {
                let waited = now.saturating_duration_since(asked.at);
                match asked.power {
                    Power::Off if waited < TURNING_OFF_FOR => PowerChange::TurningOff,
                    Power::Off => PowerChange::StillOn,
                    Power::On if waited < TURNING_ON_FOR => PowerChange::TurningOn,
                    Power::On => PowerChange::StillInStandby,
                }
            });
        }
    }
}

impl CommandError {
    /// The line that the console picker shows when the console did not
    /// turn off for this reason.
    pub(crate) fn turn_off_line(self) -> &'static str {
        match self {
            Self::RemoteOff => text::turn_off_remote_off(),
            Self::NotFound => text::turn_off_not_found(),
            Self::NotPaired => text::turn_off_not_paired(),
            Self::Refused => text::turn_off_refused(),
            Self::Unreachable => text::turn_off_unreachable(),
            Self::NoToken => text::turn_off_no_token(),
        }
    }

    /// The line that the picker shows when it did not turn on.
    pub(crate) fn turn_on_line(self) -> &'static str {
        match self {
            Self::RemoteOff => text::turn_on_remote_off(),
            Self::NotFound => text::turn_on_not_found(),
            Self::NotPaired => text::turn_on_not_paired(),
            Self::Refused => text::turn_on_refused(),
            Self::Unreachable => text::turn_on_unreachable(),
            Self::NoToken => text::turn_on_no_token(),
        }
    }
}

/// Asks the console `server_id`, as the streaming service lists it, to turn
/// to `power`, with `token`, a token for the Xbox web API. It is asked once.
pub(crate) async fn turn(
    commands: &ConsoleCommands,
    token: &XboxToken,
    server_id: &str,
    power: Power,
) -> Result<(), CommandError> {
    let command = match power {
        Power::On => "WakeUp",
        Power::Off => "TurnOff",
    };
    commands
        .send(token, server_id, "Power", command, serde_json::json!([]))
        .await
        .map(drop)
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
        turn(&commands(&server), &token(), SERVER_ID, Power::Off).await
    }

    fn listed(name: &str, power_state: &str) -> ConsoleEntry {
        ConsoleEntry {
            name: name.to_owned(),
            server_id: format!("{name}-id"),
            console_type: "XboxSeriesX".to_owned(),
            power_state: power_state.to_owned(),
            change: PowerChange::NotAsked,
        }
    }

    /// What `asked` says of Den, listed in `power_state` at `now`.
    fn den(asked: &mut PowerRequests, power_state: &str, now: Instant) -> PowerChange {
        let mut entries = [listed("Den", power_state)];
        asked.mark(&mut entries, now);
        entries[0].change
    }

    #[test]
    fn a_console_asked_to_turn_off_waits_and_then_is_still_on() {
        let start = Instant::now();
        let mut asked = PowerRequests::default();
        asked.asked("Den-id", Power::Off, start);

        assert_eq!(den(&mut asked, "On", start), PowerChange::TurningOff);
        let late = start + TURNING_OFF_FOR;
        let before = late.checked_sub(Duration::from_secs(1)).unwrap();
        assert_eq!(den(&mut asked, "On", before), PowerChange::TurningOff);
        assert_eq!(den(&mut asked, "On", late), PowerChange::StillOn);

        asked.asked("Den-id", Power::Off, late);
        assert_eq!(den(&mut asked, "On", late), PowerChange::TurningOff);
    }

    #[test]
    fn another_state_ends_the_wait_for_good() {
        let start = Instant::now();
        for after in [Duration::ZERO, TURNING_OFF_FOR] {
            let mut asked = PowerRequests::default();
            asked.asked("Den-id", Power::Off, start);
            let now = start + after;

            assert_eq!(
                den(&mut asked, "ConnectedStandby", now),
                PowerChange::NotAsked
            );
            assert_eq!(den(&mut asked, "On", now), PowerChange::NotAsked);
        }
    }

    #[test]
    fn a_session_on_the_console_ends_the_wait() {
        let start = Instant::now();
        let mut asked = PowerRequests::default();
        asked.asked("Den-id", Power::Off, start);
        asked.forget("Den-id");
        assert_eq!(den(&mut asked, "On", start), PowerChange::NotAsked);
    }

    #[test]
    fn only_the_console_that_was_asked_is_marked() {
        let start = Instant::now();
        let mut asked = PowerRequests::default();
        asked.asked("Den-id", Power::Off, start);
        let mut entries = [listed("Loft", "On"), listed("Den", "On")];
        asked.mark(&mut entries, start);
        assert_eq!(
            entries.map(|entry| entry.change),
            [PowerChange::NotAsked, PowerChange::TurningOff]
        );
    }

    #[test]
    fn a_console_asked_to_turn_on_waits_and_then_is_still_in_standby() {
        let start = Instant::now();
        let mut asked = PowerRequests::default();
        asked.asked("Den-id", Power::On, start);
        assert_eq!(den(&mut asked, STANDBY, start), PowerChange::TurningOn);
        let late = start + TURNING_ON_FOR;
        assert_eq!(den(&mut asked, STANDBY, late), PowerChange::StillInStandby);
        assert_eq!(den(&mut asked, "On", late), PowerChange::NotAsked);
        assert_eq!(den(&mut asked, STANDBY, late), PowerChange::NotAsked);

        // The last request counts.
        asked.asked("Den-id", Power::Off, start);
        asked.asked("Den-id", Power::On, start);
        assert_eq!(den(&mut asked, STANDBY, start), PowerChange::TurningOn);
    }

    #[tokio::test]
    async fn turning_on_sends_the_command_that_wakes() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(PATH))
            .respond_with(answer("OK"))
            .expect(1)
            .mount(&server)
            .await;

        let outcome = turn(&commands(&server), &token(), SERVER_ID, Power::On).await;

        assert_eq!(outcome, Ok(()));
        let requests: Vec<Request> = server.received_requests().await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(body["type"], "Power");
        assert_eq!(body["command"], "WakeUp");
        assert_eq!(body["linkedXboxId"], SERVER_ID);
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

        let outcome = turn(&commands(&server), &token(), SERVER_ID, Power::Off).await;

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
            turn(&commands, &token(), SERVER_ID, Power::Off).await,
            Err(CommandError::Unreachable)
        );
    }
}
