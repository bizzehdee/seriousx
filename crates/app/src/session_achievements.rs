//! The achievements of the game that runs in a session (#260): their list
//! over the video, and what was unlocked, asked for once a minute when the
//! user wants to be told. Nothing of them is logged.

use std::{collections::HashSet, sync::Arc, time::Duration};

use seriousx_auth::TokenManager;
use tokio::{sync::mpsc, task::JoinHandle, time::Instant};

use crate::{
    game_art::Picture,
    game_page::GamePage,
    game_progress::{self, Achievement, AchievementState, GameProgress},
    library, over_video,
    remote_pictures::{PictureFetch, PictureName, RemotePictures},
    text,
    title_info::TitleInfo,
    window_title::DASHBOARD_ID,
    xbox_api::{ApiError, XboxApi},
};

/// How often they are asked for, to tell of a new one.
const WATCH_EVERY: Duration = Duration::from_secs(60);

/// An achievement that was just unlocked: its name and its gamerscore.
type Unlocked = (String, Option<u32>);

/// What the task is told or asked.
enum Request {
    /// This title runs now; none for the dashboard.
    Runs(Option<u32>),
    /// Whether to tell of what is unlocked.
    Watch(bool),
    /// The progress in this title, for the list.
    Progress(u32),
    /// The pictures that the list lacks.
    Pictures(Vec<PictureName>),
}

/// What the task gives.
enum Outcome {
    Progress(u32, Result<GameProgress, ApiError>),
    Unlocked(Vec<Unlocked>),
    Picture(PictureName, Option<Picture>),
}

/// What is known of the title that is watched.
#[derive(Debug, Default)]
struct Watched {
    title: Option<u32>,
    /// Whether it is an Xbox 360's, once that is known.
    old: Option<bool>,
    /// The names of those unlocked; none until they were had once.
    unlocked: Option<HashSet<String>>,
}

impl Watched {
    /// The title `title` runs. True when it is another.
    fn runs(&mut self, title: Option<u32>) -> bool {
        let other = self.title != title;
        if other {
            *self = Self {
                title,
                ..Self::default()
            };
        }
        other
    }

    /// Takes the title's `achievements`. Gives those unlocked since the last
    /// time.
    fn take(&mut self, achievements: Vec<Achievement>) -> Vec<Unlocked> {
        let unlocked: Vec<Unlocked> = achievements
            .into_iter()
            .filter(|one| matches!(one.state, AchievementState::Unlocked(_)))
            .filter_map(|one| Some((one.name?, one.score)))
            .collect();
        let names = unlocked.iter().map(|(name, _)| name.clone()).collect();
        let Some(before) = self.unlocked.replace(names) else {
            return Vec::new();
        };
        let new = unlocked.into_iter();
        new.filter(|(name, _)| !before.contains(name)).collect()
    }
}

/// The line that tells of `unlocked`; none when there are none.
fn line(unlocked: &[Unlocked]) -> Option<String> {
    Some(match unlocked {
        [] => return None,
        [(name, Some(score))] => text::notice_achievement_score(name, score),
        [(name, None)] => text::notice_achievement(name),
        several => text::notice_achievements(several.len() as u64),
    })
}

/// The list over the video, while it is open.
struct List {
    title: u32,
    page: GamePage,
}

/// The session's side: what runs, the list, and the way to the task.
pub(crate) struct SessionAchievements {
    requests: mpsc::UnboundedSender<Request>,
    outcomes: std::sync::mpsc::Receiver<Outcome>,
    task: JoinHandle<()>,
    title: Option<u32>,
    list: Option<List>,
    pictures: RemotePictures,
}

impl SessionAchievements {
    /// Starts the task for one session; `watch` is whether to tell of what
    /// is unlocked. None, with a line in the log, when it cannot start.
    pub(crate) fn start(manager: Arc<TokenManager>, watch: bool) -> Option<Self> {
        let clients = XboxApi::new().and_then(|api| Ok((api, PictureFetch::new()?)));
        let (api, pictures) = clients
            .inspect_err(|error| tracing::warn!(%error, "no achievements in this session"))
            .ok()?;
        let (requests, received) = mpsc::unbounded_channel();
        let (outcome, outcomes) = std::sync::mpsc::channel();
        let task = Task {
            manager,
            api,
            pictures,
            received,
            outcome,
            watched: Watched::default(),
            watch,
        };
        Some(Self {
            requests,
            outcomes,
            task: tokio::spawn(task.run()),
            title: None,
            list: None,
            pictures: RemotePictures::default(),
        })
    }

    /// The task has gone only when the session ends, so a failure is
    /// ignored.
    fn send(&self, request: Request) {
        let _ = self.requests.send(request);
    }

    /// The console runs `title` now.
    pub(crate) fn runs(&mut self, title: &TitleInfo) {
        let id = (title.id != DASHBOARD_ID).then(|| title.number());
        if id == self.title {
            return;
        }
        self.title = id;
        if self.list.take().is_some() {
            self.open();
        }
        self.send(Request::Runs(id));
    }

    pub(crate) fn watch(&self, watch: bool) {
        self.send(Request::Watch(watch));
    }

    /// Whether a game runs, which may have achievements.
    pub(crate) fn has_game(&self) -> bool {
        self.title.is_some()
    }

    pub(crate) fn is_open(&self) -> bool {
        self.list.is_some()
    }

    /// Opens the list of the game that runs.
    pub(crate) fn open(&mut self) {
        if let Some(title) = self.title {
            self.send(Request::Progress(title));
            self.list = Some(List {
                title,
                page: GamePage::of_title(title),
            });
        }
    }

    /// Takes what the task gave. Gives the line of a notice, if any is due.
    pub(crate) fn follow(&mut self, context: &egui::Context) -> Option<String> {
        let mut notice = None;
        while let Ok(outcome) = self.outcomes.try_recv() {
            match outcome {
                Outcome::Progress(title, progress) => {
                    if let Some(list) = self.list.as_mut().filter(|list| list.title == title) {
                        list.page.answered(title, progress);
                    }
                }
                Outcome::Unlocked(unlocked) => notice = line(&unlocked).or(notice),
                Outcome::Picture(name, picture) => self.pictures.fetched(context, name, picture),
            }
        }
        notice
    }

    /// Draws the list, while it is open.
    pub(crate) fn show(&mut self, ui: &egui::Ui) {
        let Some(list) = &mut self.list else {
            return;
        };
        let pictures = &mut self.pictures;
        let heading = |ui: &mut egui::Ui| {
            ui.heading(text::game_achievements());
        };
        let ((), closed) = over_video::show(ui, "session achievements", heading, |ui| {
            list.page.show_progress(ui, pictures);
        });
        if closed {
            self.list = None;
        }
        let wanted = self.pictures.take_wanted();
        if !wanted.is_empty() {
            self.send(Request::Pictures(wanted));
        }
    }
}

impl Drop for SessionAchievements {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The side that asks Xbox Live, apart from the session's own work.
struct Task {
    manager: Arc<TokenManager>,
    api: XboxApi,
    pictures: PictureFetch,
    received: mpsc::UnboundedReceiver<Request>,
    outcome: std::sync::mpsc::Sender<Outcome>,
    watched: Watched,
    watch: bool,
}

impl Task {
    async fn run(mut self) {
        let mut due = Instant::now();
        loop {
            let watches = self.watch && self.watched.title.is_some();
            let outcome = tokio::select! {
                request = self.received.recv() => match request {
                    None => return,
                    Some(Request::Runs(title)) => {
                        if self.watched.runs(title) {
                            due = Instant::now();
                        }
                        continue;
                    }
                    Some(Request::Watch(watch)) => {
                        // What was unlocked meanwhile is not new.
                        self.watched.unlocked = None;
                        self.watch = watch;
                        due = Instant::now();
                        continue;
                    }
                    Some(Request::Pictures(wanted)) => {
                        self.pictures.want(wanted);
                        continue;
                    }
                    Some(Request::Progress(title)) => {
                        Outcome::Progress(title, self.progress(title).await)
                    }
                },
                (name, picture) = self.pictures.next() => Outcome::Picture(name, picture),
                () = tokio::time::sleep_until(due), if watches => {
                    let new = self.look().await;
                    due = Instant::now() + WATCH_EVERY;
                    Outcome::Unlocked(new)
                }
            };
            if self.outcome.send(outcome).is_err() {
                return;
            }
        }
    }

    async fn progress(&self, title: u32) -> Result<GameProgress, ApiError> {
        let language = text::language().tag();
        match library::token(&self.manager).await {
            Ok(token) => game_progress::ask(&self.api, &token, language, title).await,
            Err(_) => Err(ApiError::NoToken),
        }
    }

    /// Asks for the achievements of the title watched. Gives the new ones;
    /// none after a failure, which leaves them for the next time.
    async fn look(&mut self) -> Vec<Unlocked> {
        let (Some(title), Ok(token)) = (self.watched.title, library::token(&self.manager).await)
        else {
            return Vec::new();
        };
        let language = text::language().tag();
        let old = &mut self.watched.old;
        match game_progress::achievements(&self.api, &token, language, title, old).await {
            Ok(achievements) => self.watched.take(achievements),
            Err(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    fn achievement(name: &str, unlocked: bool) -> Achievement {
        Achievement {
            name: Some(name.to_owned()),
            description: None,
            score: (name != "Unscored").then_some(20),
            state: if unlocked {
                AchievementState::Unlocked(None)
            } else {
                AchievementState::Locked(None)
            },
            icon: None,
        }
    }

    #[test]
    fn what_is_unlocked_is_told_once_and_never_at_first() {
        let mut watched = Watched::default();
        assert!(watched.runs(Some(7)));
        let mut told = |unlocked: &[&str]| {
            let all = ["One", "Two", "Unscored"];
            let all = all.map(|name| achievement(name, unlocked.contains(&name)));
            line(&watched.take(all.into()))
        };
        assert_eq!(told(&["One"]), None, "unlocked before");
        assert_eq!(told(&["One"]), None);
        assert_eq!(
            told(&["One", "Two"]).as_deref(),
            Some("Achievement unlocked: Two, 20 G")
        );
        assert_eq!(told(&["One", "Two"]), None);
        assert_eq!(
            told(&["One", "Two", "Unscored"]).as_deref(),
            Some("Achievement unlocked: Unscored")
        );
        told(&[]);
        assert_eq!(
            told(&["One", "Two"]).as_deref(),
            Some("2 achievements unlocked")
        );

        assert!(!watched.runs(Some(7)), "the console says it again");
        assert!(watched.runs(Some(8)));
        assert_eq!(
            watched.take(vec![achievement("Other", true)]),
            [],
            "another game"
        );
    }

    /// The session's side alone, and the requests that it makes.
    fn alone() -> (
        SessionAchievements,
        mpsc::UnboundedReceiver<Request>,
        std::sync::mpsc::Sender<Outcome>,
    ) {
        let (requests, received) = mpsc::unbounded_channel();
        let (outcome, outcomes) = std::sync::mpsc::channel();
        let session = SessionAchievements {
            requests,
            outcomes,
            task: tokio::spawn(std::future::pending()),
            title: None,
            list: None,
            pictures: RemotePictures::default(),
        };
        (session, received, outcome)
    }

    fn title(id: &str) -> TitleInfo {
        TitleInfo {
            id: id.to_owned(),
            package: None,
        }
    }

    #[tokio::test]
    async fn the_list_is_that_of_the_game_that_runs_and_closes_with_escape() {
        let (mut session, mut requests, outcome) = alone();
        session.runs(&title(DASHBOARD_ID));
        session.open();
        assert!(!session.has_game() && !session.is_open());
        session.runs(&title("0000000A"));
        assert!(matches!(requests.try_recv(), Ok(Request::Runs(Some(10)))));
        session.open();
        assert!(matches!(requests.try_recv(), Ok(Request::Progress(10))));

        let context = theme::new_context();
        let progress = GameProgress {
            achievements: Some(vec![achievement("Two", true)]),
            ..GameProgress::default()
        };
        for (of, shown) in [(11, false), (10, true)] {
            let answer = Outcome::Progress(of, Ok(progress.clone()));
            outcome.send(answer).unwrap();
            assert_eq!(session.follow(&context), None);
            let size = egui::vec2(1280.0, 720.0);
            let mut texts = Vec::new();
            for _ in 0..2 {
                texts = theme::testing::frame(&context, size, Vec::new(), |ui| session.show(ui));
            }
            let has = texts.iter().any(|(text, _)| text == "Two");
            assert_eq!(has, shown, "of the game {of}: {texts:?}");
        }

        // Another game starts, and then none runs.
        session.runs(&title("0000000B"));
        assert!(session.is_open());
        session.runs(&title(DASHBOARD_ID));
        assert!(!session.is_open());

        session.runs(&title("0000000A"));
        session.open();
        let escape = crate::ui_pad::events_for_key(egui::Key::Escape);
        theme::testing::frame(&context, egui::vec2(1280.0, 720.0), escape, |ui| {
            session.show(ui);
        });
        assert!(!session.is_open());
    }
}
