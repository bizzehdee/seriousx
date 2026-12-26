//! Installing a game that the account owns on a console, and how far that is
//! (#252, [record](../../../docs/decisions/install.md)).
//!
//! What is installed says what the user plays: nothing of it is logged.

use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

use serde::Deserialize;
use serde_json::{Value, json};
use seriousx_auth::XboxToken;
use seriousx_signalling::is_product_id;

use crate::{
    console_command::{CommandError, ConsoleCommands},
    text,
};

/// How often the downloads are asked for while one runs, and while one only
/// waits.
const RUNNING_EVERY: Duration = Duration::from_secs(5);
const WAITING_EVERY: Duration = Duration::from_secs(30);
/// How often they are asked for at most while the library does not show, for
/// the notification when an install from here ends (#258).
const BACKGROUND_EVERY: Duration = Duration::from_secs(60);
/// How long a console may take until the download that it took shows.
const START_WITHIN: Duration = Duration::from_secs(120);
/// How long the console's list may take to have a game after its download.
const LIST_WITHIN: Duration = Duration::from_secs(60);
/// A download is slow when it gets less than this many bytes a second, over
/// at least this long.
const SLOW: u64 = 1_000_000;
const SLOW_OVER: Duration = Duration::from_secs(30);

/// Asks the console `server_id` to install the game `product_id`, once, and
/// gives whether it took that. One whose answer is not known in time counts
/// as taken: the downloads tell the rest.
pub(crate) async fn install(
    commands: &ConsoleCommands,
    token: &XboxToken,
    server_id: &str,
    product_id: &str,
) -> Result<(), CommandError> {
    if !is_product_id(product_id) {
        return Err(CommandError::Refused);
    }
    commands
        .send_and_wait(
            token,
            server_id,
            "InstallPackages",
            json!([{ "bigCatIdList": product_id }]),
        )
        .await
}

/// A download on a console, as it last reported it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Download {
    /// The store's product ID, in capitals.
    product_id: String,
    /// When it was reported, in the service's words: only to tell one
    /// report from another.
    time: String,
    stage: Stage,
    have: u64,
    total: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Running,
    Complete,
    Failed,
    /// Any other state that the service names.
    Waiting,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Events {
    #[serde(default)]
    install_events: Option<Vec<Value>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    one_store_product_id: Option<String>,
    event_time: Option<String>,
    transfer_state: Option<String>,
    h_result: Option<i64>,
    streamed_bytes: Option<f64>,
    total_bytes: Option<f64>,
}

impl Event {
    fn download(self) -> Option<Download> {
        let stage = match self.transfer_state.as_deref() {
            _ if self.h_result.is_some_and(|code| code != 0) => Stage::Failed,
            Some("Running") => Stage::Running,
            Some("Complete") => Stage::Complete,
            _ => Stage::Waiting,
        };
        Some(Download {
            product_id: self.one_store_product_id?.to_ascii_uppercase(),
            time: self.event_time.unwrap_or_default(),
            stage,
            have: self.streamed_bytes.unwrap_or(0.0) as u64,
            total: self.total_bytes.unwrap_or(0.0) as u64,
        })
    }
}

/// The downloads of the console `server_id`; those done are among them for
/// some time.
pub(crate) async fn downloads(
    commands: &ConsoleCommands,
    token: &XboxToken,
    server_id: &str,
) -> Result<Vec<Download>, CommandError> {
    let events: Events = commands.install_events(token, server_id).await?;
    Ok(events
        .install_events
        .unwrap_or_default()
        .into_iter()
        .filter_map(|event| serde_json::from_value::<Event>(event).ok()?.download())
        .collect())
}

/// How an install stands, for the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstallState {
    /// The console is being asked.
    Asking,
    /// The console took it; no download shows yet.
    Starting,
    Running {
        percent: u8,
        slow: bool,
    },
    /// Neither running nor done.
    Waiting {
        percent: u8,
    },
    /// The console reported an error.
    Problem,
    /// The console took it, and no download showed in time.
    NotStarted,
    Refused(CommandError),
}

impl InstallState {
    /// Whether the install goes on, so that it is not to be asked for again.
    pub(crate) fn goes_on(self) -> bool {
        matches!(
            self,
            Self::Asking | Self::Starting | Self::Running { .. } | Self::Waiting { .. }
        )
    }

    /// The line that tells it.
    pub(crate) fn line(self) -> String {
        match self {
            Self::Asking => text::install_asking().to_owned(),
            Self::Starting => text::install_starting().to_owned(),
            Self::Running { percent, .. } => text::install_running(percent),
            Self::Waiting { percent } => text::install_waiting(percent),
            Self::Problem => text::install_problem().to_owned(),
            Self::NotStarted => text::install_not_started().to_owned(),
            Self::Refused(error) => match error {
                CommandError::RemoteOff => text::install_remote_off(),
                CommandError::NotFound => text::install_not_found(),
                CommandError::NotPaired => text::install_not_paired(),
                CommandError::Refused => text::install_refused(),
                CommandError::Unreachable => text::install_unreachable(),
                CommandError::NoToken => text::install_no_token(),
            }
            .to_owned(),
        }
    }
}

/// An install that the user asked for here, or one that was seen to end.
#[derive(Debug)]
struct Asked {
    stage: AskedStage,
    /// The time of the report that was there before, of an earlier install.
    before: Option<String>,
    /// Whether its failure was noted in [`Installs::ended`].
    failed: bool,
}

#[derive(Debug, Clone, Copy)]
enum AskedStage {
    Sending,
    Taken(Instant),
    Refused(CommandError),
    /// Its download ended, and the console's list is to have it.
    Done(Instant),
}

/// How fast a download goes.
#[derive(Debug)]
struct Pace {
    since: Instant,
    have: u64,
    slow: bool,
}

/// The installs of the console whose library shows, by product ID in
/// capitals.
#[derive(Debug, Default)]
pub(crate) struct Installs {
    server_id: String,
    seen: HashMap<String, Download>,
    asked: HashMap<String, Asked>,
    pace: HashMap<String, Pace>,
    /// Whether the downloads are being asked for.
    asking: bool,
    /// When they were asked for last.
    asked_at: Option<Instant>,
    /// The installs asked for here that ended, by product ID in capitals,
    /// and whether the game is on the console.
    ended: Vec<(String, bool)>,
    /// When they are to be asked for again; none when nothing goes on.
    again: Option<Instant>,
    /// Whether the console's games are to be listed again.
    relist: bool,
}

impl Installs {
    /// The library of the console `server_id` opened at `now`: its downloads
    /// are asked for once, as one may have started elsewhere.
    pub(crate) fn open(&mut self, server_id: &str, now: Instant) {
        if self.server_id != server_id {
            *self = Self {
                server_id: server_id.to_owned(),
                ..Self::default()
            };
        }
        self.again = Some(now);
    }

    /// The user asked for the install of `product_id`.
    pub(crate) fn ask(&mut self, product_id: &str) {
        let id = product_id.to_ascii_uppercase();
        let asked = Asked {
            stage: AskedStage::Sending,
            before: self.seen.get(&id).map(|download| download.time.clone()),
            failed: false,
        };
        self.pace.remove(&id);
        self.asked.insert(id, asked);
    }

    /// Takes what the console `server_id` said to the install.
    pub(crate) fn taken(
        &mut self,
        server_id: &str,
        product_id: &str,
        result: Result<(), CommandError>,
        now: Instant,
    ) {
        if self.server_id != server_id {
            return;
        }
        if let Some(asked) = self.asked.get_mut(&product_id.to_ascii_uppercase()) {
            asked.stage = match result {
                Ok(()) => AskedStage::Taken(now),
                Err(error) => AskedStage::Refused(error),
            };
            self.again = Some(now);
        }
    }

    /// The requests that run were given up at `now`, as a session starts.
    /// Whether the console took an install is then only told by its
    /// downloads.
    pub(crate) fn given_up(&mut self, now: Instant) {
        self.asking = false;
        for asked in self.asked.values_mut() {
            if matches!(asked.stage, AskedStage::Sending) {
                asked.stage = AskedStage::Taken(now);
            }
        }
    }

    /// The request for the downloads was given up, as the library was left.
    pub(crate) fn not_asking(&mut self) {
        self.asking = false;
    }

    /// The console whose downloads are to be asked for at `now`, while the
    /// library shows. Counts as asked then.
    pub(crate) fn take_due(&mut self, now: Instant) -> Option<String> {
        if self.asking || self.again.is_none_or(|again| again > now) {
            return None;
        }
        self.asking = true;
        self.asked_at = Some(now);
        Some(self.server_id.clone())
    }

    /// As [`Installs::take_due`], while the library does not show: only for
    /// an install asked for here, and less often.
    pub(crate) fn take_due_in_background(&mut self, now: Instant) -> Option<String> {
        self.next_due_in_background().filter(|due| *due <= now)?;
        self.take_due(now)
    }

    /// When the downloads are to be asked for next while the library does
    /// not show.
    pub(crate) fn next_due_in_background(&self) -> Option<Instant> {
        if !self.waits_for_one() {
            return None;
        }
        let earliest = self
            .asked_at
            .and_then(|at| at.checked_add(BACKGROUND_EVERY));
        self.next_due()
            .map(|due| earliest.map_or(due, |earliest| due.max(earliest)))
    }

    /// Whether an install that was asked for here goes on.
    pub(crate) fn waits_for_one(&self) -> bool {
        self.asked
            .values()
            .any(|asked| matches!(asked.stage, AskedStage::Taken(_)))
    }

    /// The installs asked for here that ended since the last call, by
    /// product ID in capitals, and whether the game is on the console.
    pub(crate) fn take_ended(&mut self) -> Vec<(String, bool)> {
        std::mem::take(&mut self.ended)
    }

    /// When the downloads are to be asked for next.
    pub(crate) fn next_due(&self) -> Option<Instant> {
        self.again.filter(|_| !self.asking)
    }

    /// Whether the console's games are to be listed again, once.
    pub(crate) fn take_relist(&mut self) -> bool {
        std::mem::take(&mut self.relist)
    }

    /// Takes the downloads of the console `server_id` at `now`; `installed`
    /// are the product IDs, in capitals, of the games that it has, whose
    /// updates do not count.
    pub(crate) fn answered(
        &mut self,
        server_id: &str,
        result: Result<Vec<Download>, CommandError>,
        installed: &HashSet<String>,
        now: Instant,
    ) {
        if self.server_id != server_id {
            return;
        }
        self.asking = false;
        if let Ok(downloads) = result {
            let before = std::mem::take(&mut self.seen);
            for download in downloads {
                if !installed.contains(&download.product_id) {
                    self.follow(&download, before.get(&download.product_id), now);
                    self.seen.insert(download.product_id.clone(), download);
                }
            }
        }
        self.asked.retain(|_, asked| match asked.stage {
            AskedStage::Done(at) => now.duration_since(at) < LIST_WITHIN,
            _ => true,
        });
        let done = |asked: &Asked| matches!(asked.stage, AskedStage::Done(_));
        self.relist |= self.asked.values().any(done);
        self.again = self.wait(now).and_then(|wait| now.checked_add(wait));
    }

    /// Notes how fast `download` goes and whether it ended since `before`,
    /// the last report.
    fn follow(&mut self, download: &Download, before: Option<&Download>, now: Instant) {
        let id = &download.product_id;
        if download.stage == Stage::Failed
            && let Some(asked) = self.asked.get_mut(id)
            && matches!(asked.stage, AskedStage::Taken(_))
            && asked.before.as_ref() != Some(&download.time)
            && !std::mem::replace(&mut asked.failed, true)
        {
            self.ended.push((id.clone(), false));
        }
        if download.stage == Stage::Complete {
            let ran = before.is_some_and(|before| before.stage != Stage::Complete);
            let waited = self.asked.get(id).is_some_and(|asked| {
                matches!(asked.stage, AskedStage::Taken(_))
                    && asked.before.as_ref() != Some(&download.time)
            });
            if waited {
                self.ended.push((id.clone(), true));
            }
            if ran || waited {
                let asked = Asked {
                    stage: AskedStage::Done(now),
                    before: None,
                    failed: false,
                };
                self.asked.insert(id.clone(), asked);
            }
        }
        let pace = self.pace.entry(id.clone()).or_insert(Pace {
            since: now,
            have: download.have,
            slow: false,
        });
        let over = now.duration_since(pace.since);
        if over >= SLOW_OVER {
            let got = download.have.saturating_sub(pace.have);
            *pace = Pace {
                since: now,
                have: download.have,
                slow: got < SLOW * over.as_secs(),
            };
        }
    }

    /// How long to wait before the downloads are asked for again; none when
    /// nothing goes on.
    fn wait(&self, now: Instant) -> Option<Duration> {
        let ids: HashSet<&String> = self.seen.keys().chain(self.asked.keys()).collect();
        ids.into_iter()
            .filter_map(|id| match self.state(id, now)? {
                InstallState::Starting | InstallState::Running { .. } => Some(RUNNING_EVERY),
                InstallState::Waiting { .. } => Some(WAITING_EVERY),
                _ => None,
            })
            .min()
    }

    /// The console's list has the games `installed`, product IDs in
    /// capitals.
    pub(crate) fn listed(&mut self, installed: &HashSet<String>) {
        for (id, asked) in &self.asked {
            // The list may have it before its download is seen to end.
            if installed.contains(id) && matches!(asked.stage, AskedStage::Taken(_)) {
                self.ended.push((id.clone(), true));
            }
        }
        self.asked.retain(|id, _| !installed.contains(id));
        self.seen.retain(|id, _| !installed.contains(id));
    }

    /// How the install of the game `product_id` stands at `now`; none when
    /// there is none.
    pub(crate) fn state(&self, product_id: &str, now: Instant) -> Option<InstallState> {
        let id = product_id.to_ascii_uppercase();
        let asked = self.asked.get(&id);
        let download = self.seen.get(&id).filter(|download| {
            asked.is_none_or(|asked| asked.before.as_ref() != Some(&download.time))
        });
        let taken = match asked.map(|asked| asked.stage) {
            Some(AskedStage::Sending) => return Some(InstallState::Asking),
            Some(AskedStage::Refused(error)) => return Some(InstallState::Refused(error)),
            Some(AskedStage::Done(_)) => {
                return Some(InstallState::Running {
                    percent: 100,
                    slow: false,
                });
            }
            Some(AskedStage::Taken(at)) => Some(at),
            None => None,
        };
        let Some(download) = download else {
            let late = now.duration_since(taken?) >= START_WITHIN;
            return Some(if late {
                InstallState::NotStarted
            } else {
                InstallState::Starting
            });
        };
        let percent = match download.total {
            0 => 0,
            total => (download.have.min(total) as f64 / total as f64 * 100.0) as u8,
        };
        match download.stage {
            Stage::Running => Some(InstallState::Running {
                percent,
                slow: self.pace.get(&id).is_some_and(|pace| pace.slow),
            }),
            Stage::Waiting => Some(InstallState::Waiting { percent }),
            // Those of an install that was not asked for here may be old.
            Stage::Failed => taken.map(|_| InstallState::Problem),
            Stage::Complete => None,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_partial_json, header, method, path},
    };

    use super::*;
    use crate::console_command::{
        COMMANDS_PATH,
        tests::{SERVER_ID, commands, token},
    };

    /// A download of the game `product_id`: `have` of 1000 bytes.
    pub(crate) fn download(product_id: &str, time: &str, state: &str, have: f64) -> Download {
        Event {
            one_store_product_id: Some(product_id.to_owned()),
            event_time: Some(time.to_owned()),
            transfer_state: Some(state.to_owned()),
            h_result: Some(0),
            streamed_bytes: Some(have),
            total_bytes: Some(1000.0),
        }
        .download()
        .unwrap()
    }

    async fn sent(server: &MockServer, code: &str) {
        Mock::given(method("POST"))
            .and(path(COMMANDS_PATH))
            .and(body_partial_json(json!({
                "type": "Shell", "command": "InstallPackages", "linkedXboxId": SERVER_ID,
                "parameters": [{ "bigCatIdList": "AAA1" }],
            })))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(
                    json!({ "status": { "errorCode": code }, "opId": "operation-1" }),
                ),
            )
            .expect(1)
            .mount(server)
            .await;
    }

    fn outcome(succeeded: bool, code: Value) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({
            "status": { "errorCode": "OK" },
            "opStatusList": [{
                "opId": "operation-1", "operationStatus": "in the service's words",
                "succeeded": succeeded, "xccsErrorCode": code,
            }],
        }))
    }

    #[tokio::test]
    async fn the_command_is_sent_once_and_its_outcome_read() {
        for (code, result) in [
            (json!("OK"), Ok(())),
            (json!("Elsewhere"), Err(CommandError::Refused)),
        ] {
            let server = MockServer::start().await;
            sent(&server, "OK").await;
            Mock::given(method("GET"))
                .and(path("/opStatus"))
                .and(header("x-xbl-contract-version", "3"))
                .and(header("x-xbl-opId", "operation-1"))
                .and(header("x-xbl-deviceId", SERVER_ID))
                .respond_with(outcome(code == "OK", code))
                .mount(&server)
                .await;
            assert_eq!(
                install(&commands(&server), &token(), SERVER_ID, "AAA1").await,
                result
            );
        }
        let server = MockServer::start().await;
        sent(&server, "XboxNotPaired").await;
        assert_eq!(
            install(&commands(&server), &token(), SERVER_ID, "AAA1").await,
            Err(CommandError::NotPaired)
        );
        assert_eq!(
            install(&commands(&server), &token(), SERVER_ID, "../x").await,
            Err(CommandError::Refused),
            "and nothing was sent"
        );
    }

    #[tokio::test]
    async fn an_outcome_that_is_pending_or_missing_is_asked_for_again() {
        let server = MockServer::start().await;
        sent(&server, "OK").await;
        for reply in [ResponseTemplate::new(500), outcome(false, Value::Null)] {
            Mock::given(method("GET"))
                .respond_with(reply)
                .up_to_n_times(1)
                .mount(&server)
                .await;
        }
        Mock::given(method("GET"))
            .respond_with(outcome(true, json!("OK")))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(
            install(&commands(&server), &token(), SERVER_ID, "AAA1").await,
            Ok(())
        );
    }

    #[tokio::test]
    async fn the_downloads_are_read_one_by_one() {
        let server = MockServer::start().await;
        let event = |id: Value, state: &str, code: i64| {
            json!({
                "oneStoreProductId": id, "eventTime": "t", "transferState": state,
                "hResult": code, "streamedBytes": 500.0, "totalBytes": 1000.0,
            })
        };
        Mock::given(method("GET"))
            .and(path(format!("/consoles/{SERVER_ID}/installEvents")))
            .and(header("x-xbl-contract-version", "4"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": { "errorCode": "OK" },
                "installEvents": [
                    event(json!("aaa1"), "Running", 0),
                    event(json!("BBB2"), "Running", -5),
                    event(Value::Null, "Running", 0),
                    "not an event",
                ],
            })))
            .mount(&server)
            .await;
        let failed = Download {
            stage: Stage::Failed,
            ..download("BBB2", "t", "Running", 500.0)
        };
        assert_eq!(
            downloads(&commands(&server), &token(), SERVER_ID).await,
            Ok(vec![download("AAA1", "t", "Running", 500.0), failed])
        );
    }

    fn opened(now: Instant) -> Installs {
        let mut installs = Installs::default();
        installs.open("CONSOLE1", now);
        installs
    }

    fn answer(installs: &mut Installs, downloads: Vec<Download>, now: Instant) {
        installs.answered("CONSOLE1", Ok(downloads), &HashSet::new(), now);
    }

    fn running(percent: u8, slow: bool) -> Option<InstallState> {
        Some(InstallState::Running { percent, slow })
    }

    #[test]
    fn an_install_goes_from_the_question_to_the_consoles_list() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut installs = opened(start);
        assert_eq!(installs.take_due(start).as_deref(), Some("CONSOLE1"));
        assert_eq!(installs.take_due(start), None, "asked already");
        // Of an install long ago.
        let old = download("AAA1", "old", "Complete", 1000.0);
        answer(&mut installs, vec![old.clone()], start);
        assert_eq!(installs.state("AAA1", start), None);
        assert_eq!(installs.next_due(), None, "nothing goes on");
        assert!(!installs.take_relist());

        installs.ask("aaa1");
        assert_eq!(installs.state("AAA1", start), Some(InstallState::Asking));
        installs.taken("CONSOLE1", "aaa1", Ok(()), start);
        assert_eq!(installs.take_due(start).as_deref(), Some("CONSOLE1"));
        answer(&mut installs, vec![old], start);
        assert_eq!(installs.state("AAA1", start), Some(InstallState::Starting));
        assert_eq!(installs.next_due(), Some(at(5)));
        assert_eq!(installs.take_due(at(4)), None);

        let new = |time: &str, state: &str, have| vec![download("AAA1", time, state, have)];
        answer(&mut installs, new("1", "Running", 429.0), at(5));
        assert_eq!(installs.state("AAA1", at(5)), running(42, false));
        answer(&mut installs, new("2", "Paused", 429.0), at(10));
        assert_eq!(
            installs.state("AAA1", at(10)),
            Some(InstallState::Waiting { percent: 42 })
        );
        assert_eq!(installs.next_due(), Some(at(40)));
        assert!(!installs.take_relist());
        answer(&mut installs, new("3", "Complete", 1000.0), at(40));
        assert_eq!(installs.state("AAA1", at(40)), running(100, false));
        assert!(installs.take_relist(), "the console's list has it now");

        installs.listed(&HashSet::from(["AAA1".to_owned()]));
        assert_eq!(installs.state("AAA1", at(41)), None);
    }

    #[test]
    fn only_an_install_from_here_is_told_to_have_ended_and_once() {
        let start = Instant::now();
        let one = |id: &str, time: &str, state: &str| vec![download(id, time, state, 10.0)];
        let mut installs = opened(start);
        let ask = |installs: &mut Installs| {
            installs.ask("AAA1");
            installs.taken("CONSOLE1", "AAA1", Ok(()), start);
        };
        answer(&mut installs, one("BBB2", "1", "Running"), start);
        answer(&mut installs, one("BBB2", "2", "Complete"), start);
        assert_eq!(installs.take_ended(), [], "from elsewhere");

        let failed = |time: &str| Download {
            stage: Stage::Failed,
            ..download("AAA1", time, "Running", 10.0)
        };
        ask(&mut installs);
        for _ in 0..2 {
            answer(&mut installs, vec![failed("3")], start);
        }
        assert_eq!(installs.take_ended(), [("AAA1".to_owned(), false)]);
        // Again: the old failure is not this one's.
        ask(&mut installs);
        answer(&mut installs, vec![failed("3")], start);
        assert_eq!(installs.take_ended(), []);
        for _ in 0..2 {
            answer(&mut installs, one("AAA1", "4", "Complete"), start);
        }
        installs.listed(&HashSet::from(["AAA1".to_owned()]));
        assert_eq!(installs.take_ended(), [("AAA1".to_owned(), true)]);

        ask(&mut installs);
        installs.listed(&HashSet::from(["AAA1".to_owned()]));
        assert_eq!(installs.take_ended(), [("AAA1".to_owned(), true)]);
    }

    #[test]
    fn in_the_background_only_an_install_from_here_is_followed_once_a_minute() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let running = || vec![download("AAA1", "1", "Running", 10.0)];
        let mut installs = opened(start);
        assert_eq!(installs.take_due(start).as_deref(), Some("CONSOLE1"));
        answer(&mut installs, running(), start);
        assert_eq!(installs.next_due(), Some(at(5)));
        assert_eq!(installs.take_due_in_background(at(600)), None, "elsewhere");

        installs.ask("AAA1");
        installs.taken("CONSOLE1", "AAA1", Ok(()), at(5));
        assert_eq!(installs.next_due_in_background(), Some(at(60)));
        assert_eq!(installs.take_due_in_background(at(59)), None);
        let due = installs.take_due_in_background(at(60));
        assert_eq!(due.as_deref(), Some("CONSOLE1"));
        answer(&mut installs, running(), at(61));
        assert_eq!(installs.next_due_in_background(), Some(at(120)));
    }

    #[test]
    fn a_failure_and_a_silence_are_told() {
        let start = Instant::now();
        let mut installs = opened(start);
        installs.ask("AAA1");
        installs.taken("CONSOLE1", "AAA1", Err(CommandError::RemoteOff), start);
        let state = installs.state("AAA1", start).unwrap();
        assert_eq!(state, InstallState::Refused(CommandError::RemoteOff));
        assert!(!state.goes_on(), "it can be asked for again");

        installs.ask("AAA1");
        // A session started before the answer.
        installs.given_up(start);
        assert_eq!(installs.state("AAA1", start), Some(InstallState::Starting));
        let late = start + START_WITHIN;
        assert_eq!(installs.state("AAA1", late), Some(InstallState::NotStarted));
        answer(&mut installs, Vec::new(), late);
        assert_eq!(installs.next_due(), None);

        let failed = Download {
            stage: Stage::Failed,
            ..download("AAA1", "1", "Running", 10.0)
        };
        answer(&mut installs, vec![failed.clone()], late);
        assert_eq!(installs.state("AAA1", late), Some(InstallState::Problem));
        let mut other = opened(start);
        answer(&mut other, vec![failed], start);
        assert_eq!(other.state("AAA1", start), None, "not asked for here");
    }

    #[test]
    fn a_download_from_elsewhere_shows_and_an_update_does_not() {
        let start = Instant::now();
        let mut installs = opened(start);
        let both = vec![
            download("AAA1", "1", "Running", 100.0),
            download("BBB2", "1", "Running", 100.0),
        ];
        let installed = HashSet::from(["BBB2".to_owned()]);
        installs.answered("CONSOLE1", Ok(both), &installed, start);
        assert_eq!(installs.state("AAA1", start), running(10, false));
        assert_eq!(installs.state("BBB2", start), None);
        // A game without a size yet.
        let mut empty = download("AAA1", "2", "Running", 0.0);
        empty.total = 0;
        answer(&mut installs, vec![empty], start);
        assert_eq!(installs.state("AAA1", start), running(0, false));
        answer(
            &mut installs,
            vec![download("AAA1", "3", "Complete", 1000.0)],
            start,
        );
        assert!(installs.take_relist());
        // The list never has it: it is not asked for without end.
        answer(&mut installs, Vec::new(), start + LIST_WITHIN);
        assert!(!installs.take_relist());
        assert_eq!(installs.next_due(), None);

        installs.answered(
            "OTHER",
            Ok(vec![download("CCC3", "1", "Running", 1.0)]),
            &installed,
            start,
        );
        assert_eq!(installs.state("CCC3", start), None, "another console's");
    }

    #[test]
    fn a_download_is_slow_only_when_it_stays_so() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut installs = opened(start);
        let have = |bytes: u64| Download {
            have: bytes,
            total: 1_000_000_000,
            ..download("AAA1", "1", "Running", 0.0)
        };
        for (seconds, bytes, slow) in [
            (0, 0, false),
            (10, 1_000, false),
            (30, 2_000_000, true),
            (60, 500_000_000, false),
        ] {
            answer(&mut installs, vec![have(bytes)], at(seconds));
            let state = installs.state("AAA1", at(seconds));
            let Some(InstallState::Running { slow: is, .. }) = state else {
                panic!("{state:?}");
            };
            assert_eq!(is, slow, "after {seconds} s");
        }
    }
}
