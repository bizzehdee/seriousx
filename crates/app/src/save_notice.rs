//! The notice that reports a request to save the instant replay (#207) or
//! a screenshot (#208): where it was saved, or why not.

use std::time::{Duration, Instant};

use crate::{replay::SaveOutcome, screenshot::ScreenshotOutcome};

/// How long the notice shows.
pub(crate) const SHOWN_FOR: Duration = Duration::from_secs(3);

/// The space between the notice and the window's top edge, in points:
/// below the window-mode notice, which is one line at the top.
const MARGIN: f32 = 44.0;

/// The opacity of the notice's panel, out of 255.
const PANEL_ALPHA: u8 = 200;

/// The notice of the replay's key while the session keeps no replay.
pub(crate) const REPLAY_OFF: &str = "Instant replay is off. Turn it on in Settings.";

/// The notice's text for the replay's `outcome`.
pub(crate) fn replay_text(outcome: &SaveOutcome) -> String {
    match outcome {
        SaveOutcome::Saved(name) => format!("Replay saved as {name}"),
        SaveOutcome::Empty => {
            "Nothing to save yet: the replay starts at the next keyframe.".to_owned()
        }
        SaveOutcome::Busy => "A replay is still being saved.".to_owned(),
        SaveOutcome::NoFolder => {
            "The replay was not saved: set the recordings folder in Settings.".to_owned()
        }
        SaveOutcome::Failed(reason) => {
            format!("The replay was not saved: {}", after_colon(reason))
        }
    }
}

/// The notice's text for a screenshot's `outcome`.
pub(crate) fn screenshot_text(outcome: &ScreenshotOutcome) -> String {
    match outcome {
        ScreenshotOutcome::Saved(name) => format!("Screenshot saved as {name}"),
        ScreenshotOutcome::Busy => "A screenshot is still being saved.".to_owned(),
        ScreenshotOutcome::NoFolder => {
            "The screenshot was not saved: set the screenshots folder in Settings.".to_owned()
        }
        ScreenshotOutcome::Failed(reason) => {
            format!("The screenshot was not saved: {}", after_colon(reason))
        }
    }
}

/// `reason`, a sentence, as it reads after a colon: its first letter in
/// lower case.
fn after_colon(reason: &str) -> String {
    let mut letters = reason.chars();
    let first = letters
        .next()
        .map(|first| first.to_lowercase().collect::<String>());
    format!("{}{}", first.unwrap_or_default(), letters.as_str())
}

/// The text last given, and since when it shows.
#[derive(Debug, Default)]
pub(crate) struct SaveNotice {
    text: Option<String>,
    since: Option<Instant>,
    /// How long it shows; none for the usual time.
    shown_for: Option<Duration>,
}

impl SaveNotice {
    /// Shows `text` from `now`.
    pub(crate) fn set(&mut self, text: String, now: Instant) {
        self.set_for(text, now, SHOWN_FOR);
    }

    /// Shows `text` from `now` for `shown_for`.
    pub(crate) fn set_for(&mut self, text: String, now: Instant, shown_for: Duration) {
        self.text = Some(text);
        self.since = Some(now);
        self.shown_for = Some(shown_for);
    }

    /// The text to show at `now`, and how long it still shows; none when
    /// no notice shows.
    pub(crate) fn current(&self, now: Instant) -> Option<(&str, Duration)> {
        let left = self
            .shown_for
            .unwrap_or(SHOWN_FOR)
            .checked_sub(now.saturating_duration_since(self.since?))?;
        if left.is_zero() {
            return None;
        }
        Some((self.text.as_deref()?, left))
    }

    /// Draws the notice at `now`, if one shows, and asks the UI for a frame
    /// when it ends, so that it goes away on a still screen.
    pub(crate) fn show(&self, ui: &egui::Ui, now: Instant) {
        let Some((text, left)) = self.current(now) else {
            return;
        };
        panel(
            ui,
            "save notice",
            (egui::Align2::CENTER_TOP, egui::vec2(0.0, MARGIN)),
            text,
        );
        ui.ctx().request_repaint_after(left);
    }
}

/// Draws `text` in a notice's panel, one line, at `place`: an anchor and
/// an offset from it. The notice of the end-session combination (#210)
/// uses it too.
pub(crate) fn panel(ui: &egui::Ui, id: &str, place: (egui::Align2, egui::Vec2), text: &str) {
    let (anchor, offset) = place;
    egui::Area::new(egui::Id::unique(id))
        .anchor(anchor, offset)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(PANEL_ALPHA))
                .inner_margin(6)
                .corner_radius(4)
                .show(ui, |ui| {
                    // One line, as the window-mode notice (B19).
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(text)
                                .color(egui::Color32::WHITE)
                                .strong(),
                        )
                        .extend(),
                    );
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_outcome_has_its_text() {
        assert_eq!(
            replay_text(&SaveOutcome::Saved(
                "seriousx-replay-20261219-120000.ts".to_owned()
            )),
            "Replay saved as seriousx-replay-20261219-120000.ts"
        );
        assert_eq!(
            replay_text(&SaveOutcome::Empty),
            "Nothing to save yet: the replay starts at the next keyframe."
        );
        assert_eq!(
            replay_text(&SaveOutcome::Busy),
            "A replay is still being saved."
        );
        assert_eq!(
            replay_text(&SaveOutcome::NoFolder),
            "The replay was not saved: set the recordings folder in Settings."
        );
        assert_eq!(
            replay_text(&SaveOutcome::Failed("That folder does not exist.")),
            "The replay was not saved: that folder does not exist."
        );
    }

    #[test]
    fn each_screenshot_outcome_has_its_text() {
        assert_eq!(
            screenshot_text(&ScreenshotOutcome::Saved(
                "seriousx-screenshot-20261220-102030.png".to_owned()
            )),
            "Screenshot saved as seriousx-screenshot-20261220-102030.png"
        );
        assert_eq!(
            screenshot_text(&ScreenshotOutcome::Busy),
            "A screenshot is still being saved."
        );
        assert_eq!(
            screenshot_text(&ScreenshotOutcome::NoFolder),
            "The screenshot was not saved: set the screenshots folder in Settings."
        );
        assert_eq!(
            screenshot_text(&ScreenshotOutcome::Failed(crate::screenshot::CANNOT_TAKE)),
            "The screenshot was not saved: the renderer cannot take one."
        );
    }

    #[test]
    fn the_notice_shows_for_three_seconds() {
        let start = Instant::now();
        let mut notice = SaveNotice::default();
        assert_eq!(notice.current(start), None);

        notice.set(REPLAY_OFF.to_owned(), start);

        assert_eq!(notice.current(start), Some((REPLAY_OFF, SHOWN_FOR)));
        assert_eq!(
            notice.current(start + Duration::from_secs(2)),
            Some((REPLAY_OFF, Duration::from_secs(1)))
        );
        assert_eq!(notice.current(start + SHOWN_FOR), None);
    }

    #[test]
    fn a_new_text_replaces_the_last_and_shows_from_its_time() {
        let start = Instant::now();
        let mut notice = SaveNotice::default();
        notice.set(REPLAY_OFF.to_owned(), start);

        let later = start + Duration::from_secs(2);
        notice.set(replay_text(&SaveOutcome::Busy), later);

        assert_eq!(
            notice.current(later + Duration::from_secs(2)),
            Some(("A replay is still being saved.", Duration::from_secs(1)))
        );
    }
}
