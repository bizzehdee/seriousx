//! The progress of a session start, for the loading screen: when each
//! stage began, and the lines that say how long each took.

use std::time::{Duration, Instant};

use crate::{live_session::Stage, text};

const MINUTE: Duration = Duration::from_secs(60);

/// The stages that a session start has reached, with when each began.
#[derive(Debug, Default)]
pub(crate) struct Progress {
    /// Whether the session is one of the cloud, which has no console.
    cloud: bool,
    reached: Vec<(Stage, Instant)>,
}

impl Progress {
    /// The progress of a cloud session's start (#235).
    pub(crate) fn of_cloud() -> Self {
        Self {
            cloud: true,
            ..Self::default()
        }
    }

    /// Notes that `stage` began at `at`.
    pub(crate) fn begin(&mut self, stage: Stage, at: Instant) {
        self.reached.push((stage, at));
    }

    /// One line for each stage reached at `now`: how long each finished
    /// stage took, and how long the current one has run.
    pub(crate) fn lines(&self, now: Instant) -> Vec<String> {
        let ends = self
            .reached
            .iter()
            .skip(1)
            .map(|(_, began)| Some(*began))
            .chain(std::iter::once(None));
        self.reached
            .iter()
            .zip(ends)
            .map(|(&(stage, began), end)| match end {
                Some(end) => done_line(stage, end.saturating_duration_since(began)),
                None => self.running_line(stage, now.saturating_duration_since(began)),
            })
            .collect()
    }

    /// The current stage's line at `now`, or none before the first stage.
    pub(crate) fn current(&self, now: Instant) -> Option<String> {
        self.reached
            .last()
            .map(|&(stage, began)| self.running_line(stage, now.saturating_duration_since(began)))
    }

    fn running_line(&self, stage: Stage, ran: Duration) -> String {
        let seconds = text::tenths(ran.as_secs_f64());
        match stage {
            Stage::Starting => text::progress_starting(seconds),
            Stage::Connecting if self.cloud => text::progress_connecting_cloud(seconds),
            Stage::Connecting => text::progress_connecting(seconds),
            Stage::Connected => text::progress_waiting(seconds),
        }
    }
}

/// The wait of a cloud session for a free server (#235).
#[derive(Debug, Clone, Copy)]
pub(crate) struct QueueWait {
    /// When the wait began.
    pub(crate) since: Instant,
    /// How long the service said it lasts, if it did.
    pub(crate) estimate: Option<Duration>,
}

impl QueueWait {
    /// What the loading screen says of the wait at `now`: that it waits, and
    /// about how much of the time is left, rounded up to a minute.
    pub(crate) fn lines(&self, now: Instant) -> Vec<String> {
        let mut lines = vec![text::loading_queue().to_owned()];
        if let Some(estimate) = self.estimate {
            let left = estimate.saturating_sub(now.saturating_duration_since(self.since));
            lines.push(if left < MINUTE {
                text::loading_queue_soon().to_owned()
            } else {
                text::loading_queue_minutes(left.as_millis().div_ceil(MINUTE.as_millis()) as u64)
            });
        }
        lines
    }
}

fn done_line(stage: Stage, took: Duration) -> String {
    let seconds = text::tenths(took.as_secs_f64());
    match stage {
        Stage::Starting => text::progress_ready(seconds),
        Stage::Connecting => text::progress_connected(seconds),
        // The loading screen ends with the first picture, so this stage
        // is never shown as done.
        Stage::Connected => text::progress_first_picture(seconds),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn before_any_stage_there_is_no_line() {
        let progress = Progress::default();

        assert!(progress.lines(Instant::now()).is_empty());
        assert_eq!(progress.current(Instant::now()), None);
    }

    #[test]
    fn the_current_stage_shows_its_running_time() {
        let start = Instant::now();
        let mut progress = Progress::default();
        progress.begin(Stage::Starting, start);

        assert_eq!(
            progress.lines(start + MS(3_240)),
            ["Starting the session: 3.2 s"]
        );
    }

    #[test]
    fn finished_stages_show_how_long_they_took() {
        let start = Instant::now();
        let mut progress = Progress::default();
        progress.begin(Stage::Starting, start);
        progress.begin(Stage::Connecting, start + MS(12_300));
        progress.begin(Stage::Connected, start + MS(13_400));

        assert_eq!(
            progress.lines(start + MS(13_800)),
            [
                "Session ready after 12.3 s",
                "Connected after 1.1 s",
                "Waiting for the first picture: 0.4 s",
            ]
        );
    }

    #[test]
    fn a_failure_names_the_current_stage_and_its_time() {
        let start = Instant::now();
        let mut progress = Progress::default();
        progress.begin(Stage::Starting, start);

        assert_eq!(
            progress.current(start + MS(60_000)).as_deref(),
            Some("Starting the session: 60.0 s")
        );
    }

    #[test]
    fn a_cloud_session_connects_to_a_server() {
        let start = Instant::now();
        let mut progress = Progress::of_cloud();
        progress.begin(Stage::Connecting, start);

        assert_eq!(
            progress.current(start + MS(1_500)).as_deref(),
            Some("Connecting to the server: 1.5 s")
        );
    }

    #[test]
    fn the_time_of_the_queue_counts_down_in_whole_minutes_rounded_up() {
        let since = Instant::now();
        let queue = QueueWait {
            since,
            estimate: Some(Duration::from_secs(150)),
        };

        for (after, line) in [
            (0, "About 3 minutes"),
            (30, "About 2 minutes"),
            (31, "About 2 minutes"),
            (90, "About 1 minute"),
            (91, "Less than a minute"),
            (600, "Less than a minute"),
        ] {
            assert_eq!(
                queue.lines(since + Duration::from_secs(after)),
                ["Waiting for a free server", line],
                "after {after} s"
            );
        }
    }

    #[test]
    fn a_queue_without_a_time_says_only_that_it_waits() {
        let queue = QueueWait {
            since: Instant::now(),
            estimate: None,
        };

        assert_eq!(queue.lines(Instant::now()), ["Waiting for a free server"]);
    }
}
