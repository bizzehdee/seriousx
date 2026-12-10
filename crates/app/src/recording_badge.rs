//! The badge at the top right of the video while a recording runs, and the
//! note that a recording stopped because its file could not be written.

use std::time::{Duration, Instant};

/// The space between the badge and the window's edges, in points.
const MARGIN: f32 = 8.0;

/// The opacity of the badge's panel, out of 255.
const PANEL_ALPHA: u8 = 200;

/// The badge's red.
const RED: egui::Color32 = egui::Color32::from_rgb(0xE5, 0x39, 0x35);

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
        format!("● REC {hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("● REC {minutes:02}:{seconds:02}")
    }
}

/// Draws `text` in red at the top right of the window, clear of the delay
/// overlay at the top left.
pub(crate) fn show(ui: &egui::Ui, text: &str) {
    egui::Area::new(egui::Id::unique("recording badge"))
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-MARGIN, MARGIN))
        .interactable(false)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(PANEL_ALPHA))
                .inner_margin(6)
                .corner_radius(4)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(text).color(RED).strong());
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_badge_counts_minutes_and_seconds_from_the_first_frame() {
        let first = Instant::now();

        assert_eq!(text(None, first), "● REC 00:00");
        assert_eq!(
            text(Some(first), first + Duration::from_secs(83)),
            "● REC 01:23"
        );
        assert_eq!(
            text(Some(first), first + Duration::from_secs(3_725)),
            "● REC 1:02:05"
        );
    }
}
