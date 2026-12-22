//! The badge at the top right of the video while a recording runs, and the
//! note that a recording stopped because its file could not be written.

use std::time::{Duration, Instant};

use crate::{stream_bar, theme};

/// The space between the badge and the window's side, in points.
const MARGIN: f32 = 8.0;

/// How long the note of a failed recording stays.
pub(crate) const NOTE_FOR: Duration = Duration::from_secs(5);

/// The note of a recording that stopped because a write failed.
pub(crate) const STOPPED: &str = "The recording stopped: the file could not be written.";

/// The badge's text at `now` for a recording whose first frame was
/// written at `first`, or none yet.
pub(crate) fn text(first: Option<Instant>, now: Instant) -> String {
    let seconds = first.map_or(0, |first| now.saturating_duration_since(first).as_secs());
    let (hours, minutes, seconds) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    if hours > 0 {
        format!("Recording {hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("Recording {minutes:02}:{seconds:02}")
    }
}

/// Draws `text` beside a red dot at the top right of the window, clear of the delay
/// overlay at the top left and of the stream bar.
pub(crate) fn show(ui: &egui::Ui, text: &str) {
    egui::Area::new(egui::Id::unique("recording badge"))
        .anchor(
            egui::Align2::RIGHT_TOP,
            egui::vec2(-MARGIN, stream_bar::free_from(ui.ctx())),
        )
        .interactable(false)
        .show(ui.ctx(), |ui| {
            theme::over_video().show(ui, |ui| {
                theme::low_row(ui, theme::HEADING, |ui| {
                    let (dot, _) =
                        ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(dot.center(), 6.0, theme::RECORDING);
                    ui.add(egui::Label::new(theme::semibold(text, theme::BODY)).extend());
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_badge_counts_minutes_and_seconds_from_the_first_frame() {
        let first = Instant::now();

        assert_eq!(text(None, first), "Recording 00:00");
        assert_eq!(
            text(Some(first), first + Duration::from_secs(83)),
            "Recording 01:23"
        );
        assert_eq!(
            text(Some(first), first + Duration::from_secs(3_725)),
            "Recording 1:02:05"
        );
    }
}
