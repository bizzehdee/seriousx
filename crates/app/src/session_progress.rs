//! The progress of a session start, for the loading screen: when each
//! stage began, and the lines that say how long each took.

use std::time::{Duration, Instant};

use crate::{live_session::Stage, text};

/// The stages that a session start has reached, with when each began.
#[derive(Debug, Default)]
pub(crate) struct Progress {
    reached: Vec<(Stage, Instant)>,
}

impl Progress {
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
                None => running_line(stage, now.saturating_duration_since(began)),
            })
            .collect()
    }

    /// The current stage's line at `now`, or none before the first stage.
    pub(crate) fn current(&self, now: Instant) -> Option<String> {
        self.reached
            .last()
            .map(|&(stage, began)| running_line(stage, now.saturating_duration_since(began)))
    }
}

fn running_line(stage: Stage, ran: Duration) -> String {
    let seconds = text::tenths(ran.as_secs_f64());
    match stage {
        Stage::Starting => text::progress_starting(seconds),
        Stage::Connecting => text::progress_connecting(seconds),
        Stage::Connected => text::progress_waiting(seconds),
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
}
