//! The delay overlay: the meter's lines in a panel at the top left of the
//! stream, beneath the stream bar while that shows.

use std::time::Duration;

use seriousx_pipeline::{DelaySummary, StageDelay};

use crate::{stream_bar, text, theme};

/// The overlay's distance from the window's left side, in points.
const MARGIN: f32 = 8.0;

/// The narrowest the column of the stages' names is, in characters.
const NAMES_WIDTH: usize = 8;

/// The overlay's lines for `summary`, in columns.
pub(crate) fn lines(summary: &DelaySummary) -> Vec<String> {
    let stages = [
        (text::delay_decode(), summary.decode),
        (text::delay_present(), summary.present),
        (text::delay_total(), summary.total),
    ];
    let longest = stages
        .iter()
        .map(|(name, _)| *name)
        .chain([text::delay_delay()])
        .map(|name| name.chars().count() + 1)
        .fold(NAMES_WIDTH, usize::max);
    let millis = |time: Duration| text::tenths(time.as_secs_f64() * 1000.0);
    let row = |(name, stage): (&str, StageDelay)| {
        format!(
            "{name:<longest$}{:>6} {:>6} ms",
            millis(stage.mean),
            millis(stage.max)
        )
    };
    let mut lines = vec![format!(
        "{:<longest$}{:>6} {:>6}",
        text::delay_delay(),
        text::delay_mean(),
        text::delay_max()
    )];
    lines.extend(stages.map(row));
    lines.push(text::delay_frame_rate(format!(
        "{:.0}",
        summary.frames_per_second()
    )));
    lines
}

/// Draws `lines` in the overlay's panel. No lines: nothing is drawn.
pub(crate) fn show(ui: &egui::Ui, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique("delay overlay"))
        .fixed_pos(egui::pos2(MARGIN, stream_bar::free_from(ui.ctx())))
        // A click on the overlay is the console's, not the UI's.
        .interactable(false)
        .show(ui.ctx(), |ui| {
            theme::over_video().show(ui, |ui| {
                for line in lines {
                    ui.add(egui::Label::new(egui::RichText::new(line).monospace()).extend());
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_give_each_stage_and_the_rate() {
        let stage = |mean, max| StageDelay {
            mean: Duration::from_micros(mean),
            max: Duration::from_micros(max),
        };
        let summary = DelaySummary {
            frames: 60,
            period: Duration::from_secs(1),
            decode: stage(1400, 2100),
            present: stage(300, 900),
            total: stage(1700, 2800),
        };

        assert_eq!(
            lines(&summary),
            [
                "delay     mean    max",
                "decode     1.4    2.1 ms",
                "present    0.3    0.9 ms",
                "total      1.7    2.8 ms",
                "60 frames per second",
            ]
        );
    }
}
