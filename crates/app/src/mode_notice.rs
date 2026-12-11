//! The notice that names the window mode after each switch (T135).

use std::time::{Duration, Instant};

use crate::window_mode::WindowMode;

/// How long the notice shows.
pub(crate) const SHOWN_FOR: Duration = Duration::from_secs(2);

/// The space between the notice and the window's top edge, in points.
const MARGIN: f32 = 8.0;

/// The opacity of the notice's panel, out of 255.
const PANEL_ALPHA: u8 = 200;

/// The mode last seen, and since when its notice shows.
#[derive(Debug, Default)]
pub(crate) struct ModeNotice {
    seen: Option<WindowMode>,
    since: Option<Instant>,
}

impl ModeNotice {
    /// Takes the window's mode at `now`. A mode other than the one last
    /// seen starts the notice; the first mode seen, the window's start,
    /// does not.
    pub(crate) fn update(&mut self, mode: WindowMode, now: Instant) {
        if self.seen.is_some_and(|seen| seen != mode) {
            self.since = Some(now);
        }
        self.seen = Some(mode);
    }

    /// The text to show at `now`, and how long it still shows; none when
    /// no notice shows.
    pub(crate) fn current(&self, now: Instant) -> Option<(&'static str, Duration)> {
        let since = self.since?;
        let left = SHOWN_FOR.checked_sub(now.saturating_duration_since(since))?;
        if left.is_zero() {
            return None;
        }
        Some((self.seen?.label(), left))
    }

    /// Draws the notice at `now`, if one shows, and asks the UI for a frame
    /// when it ends, so that it goes away on a still screen.
    pub(crate) fn show(&self, ui: &egui::Ui, now: Instant) {
        let Some((text, left)) = self.current(now) else {
            return;
        };
        egui::Area::new(egui::Id::unique("window mode notice"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, MARGIN))
            .interactable(false)
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_black_alpha(PANEL_ALPHA))
                    .inner_margin(6)
                    .corner_radius(4)
                    .show(ui, |ui| {
                        // One line: the area keeps the width of the last
                        // notice, which a longer name would wrap in (B19).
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
        ui.ctx().request_repaint_after(left);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The height of the notice's area after a frame drawn at `now`.
    fn notice_height(context: &egui::Context, notice: &ModeNotice, now: Instant) -> f32 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..egui::RawInput::default()
        };
        let mut output = context.run_ui(input, |ui| notice.show(ui, now));
        // No painter takes the textures in a test.
        output.textures_delta.clear();
        context
            .memory(|memory| memory.area_rect(egui::Id::unique("window mode notice")))
            .unwrap()
            .height()
    }

    #[test]
    fn the_notice_is_one_line_whatever_was_shown_before() {
        let context = egui::Context::default();
        let start = Instant::now();
        let mut notice = ModeNotice::default();
        notice.update(WindowMode::Windowed, start);
        notice.update(WindowMode::FillScreen, start);
        let mut short = 0.0;
        for _ in 0..3 {
            short = notice_height(&context, &notice, start);
        }

        notice.update(WindowMode::Exclusive, start);
        let mut long = 0.0;
        for _ in 0..3 {
            long = notice_height(&context, &notice, start);
        }

        assert!(short > 0.0);
        assert_eq!(long, short, "the longer name took more lines");
    }

    #[test]
    fn the_start_shows_no_notice() {
        let start = Instant::now();
        let mut notice = ModeNotice::default();

        notice.update(WindowMode::Exclusive, start);
        notice.update(WindowMode::Exclusive, start + Duration::from_millis(16));

        assert_eq!(notice.current(start + Duration::from_millis(16)), None);
    }

    #[test]
    fn a_switch_names_the_new_mode_for_two_seconds() {
        let start = Instant::now();
        let mut notice = ModeNotice::default();
        notice.update(WindowMode::Windowed, start);

        let switched = start + Duration::from_secs(10);
        notice.update(WindowMode::FillScreen, switched);

        assert_eq!(
            notice.current(switched),
            Some(("Windowed full screen", SHOWN_FOR))
        );
        assert_eq!(
            notice.current(switched + Duration::from_millis(1500)),
            Some(("Windowed full screen", Duration::from_millis(500)))
        );
        assert_eq!(notice.current(switched + SHOWN_FOR), None);
    }

    #[test]
    fn a_second_switch_replaces_the_notice_and_restarts_it() {
        let start = Instant::now();
        let mut notice = ModeNotice::default();
        notice.update(WindowMode::Windowed, start);
        notice.update(WindowMode::FillScreen, start);

        let again = start + Duration::from_millis(1500);
        notice.update(WindowMode::Exclusive, again);

        assert_eq!(
            notice.current(again + Duration::from_millis(1000)),
            Some(("Exclusive full screen", Duration::from_millis(1000)))
        );
    }
}
