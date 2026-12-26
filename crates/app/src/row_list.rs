//! A list of rows of the same height that the controller scrolls by going
//! from one row to the next: a game's achievements (#249) and the friends
//! (#250).

use std::ops::Range;

/// The space beneath a row.
const GAP: f32 = 8.0;
/// The space for the scroll bar.
const SCROLL_BAR: f32 = 14.0;

/// Draws `count` rows, each `height` high, in what is left of `ui`: `draw`
/// draws the row of an index in a rectangle, and gives the response of a
/// widget that can have the focus. Only the rows on the screen and one
/// beyond at each side are drawn. `scrolled_to` is the row that the list last
/// scrolled to, as it took the focus.
pub(crate) fn show(
    ui: &mut egui::Ui,
    name: &str,
    count: usize,
    height: f32,
    scrolled_to: &mut Option<usize>,
    mut draw: impl FnMut(&mut egui::Ui, usize, egui::Rect) -> egui::Response,
) {
    egui::ScrollArea::vertical()
        .id_salt(name)
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, viewport| {
            let step = height + GAP;
            ui.set_height((step * count as f32 - GAP).max(0.0));
            let area = ui.max_rect();
            for index in rows_to_draw(viewport.y_range(), step, count) {
                let rect = egui::Rect::from_min_size(
                    area.min + egui::vec2(0.0, step * index as f32),
                    egui::vec2(area.width() - SCROLL_BAR, height),
                );
                let row = draw(ui, index, rect);
                if row.has_focus() && *scrolled_to != Some(index) {
                    *scrolled_to = Some(index);
                    ui.scroll_to_rect(rect.expand(GAP), None);
                }
            }
        });
}

/// Which of `rows` rows, each `step` high with its gap, are drawn when the
/// heights `seen` of them show: those, and one beyond at each side. The
/// first row counts as beyond only when it is less than a row away.
pub(crate) fn rows_to_draw(seen: egui::Rangef, step: f32, rows: usize) -> Range<usize> {
    if seen.max < -step {
        return 0..0;
    }
    let first = (seen.min / step).floor().max(0.0) as usize;
    let last = (seen.max / step).ceil().max(0.0) as usize;
    first.saturating_sub(1).min(rows)..(last + 1).min(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_rows_near_the_screen_are_drawn() {
        let range = |min, max| egui::Rangef { min, max };
        assert_eq!(rows_to_draw(range(0.0, 500.0), 200.0, 100), 0..4);
        assert_eq!(rows_to_draw(range(450.0, 950.0), 200.0, 100), 1..6);
        assert_eq!(rows_to_draw(range(19_500.0, 20_000.0), 200.0, 100), 96..100);
        assert_eq!(rows_to_draw(range(0.0, 500.0), 200.0, 0), 0..0);
        // A group that starts below what shows.
        assert_eq!(rows_to_draw(range(-600.0, -100.0), 200.0, 100), 0..1);
        assert_eq!(rows_to_draw(range(-900.0, -300.0), 200.0, 100), 0..0);
    }
}
