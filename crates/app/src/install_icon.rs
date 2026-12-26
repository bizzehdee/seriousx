//! The mark on the tile of an owned game that is not on the console (#252),
//! drawn by the client: an arrow onto a tray, or how far the install is.

use egui::{Align2, CornerRadius, FontId, Rect, Stroke, pos2, vec2};

use crate::theme;

/// The badge's size and its distance from the tile's corner, in points, as
/// those of the cloud at the other corner.
const BADGE: egui::Vec2 = vec2(44.0, 34.0);
const WIDE: f32 = 64.0;
const INSET: f32 = 8.0;

/// Draws the badge at the top left of the tile at `tile`, with `progress`
/// in place of the arrow when there is any.
pub(crate) fn paint(painter: &egui::Painter, tile: Rect, progress: Option<&str>) {
    let width = if progress.is_some() { WIDE } else { BADGE.x };
    let badge = Rect::from_min_size(
        pos2(tile.left() + INSET, tile.top() + INSET),
        vec2(width, BADGE.y),
    );
    painter.rect_filled(badge, CornerRadius::same(10), theme::GROUND);
    let centre = badge.center();
    if let Some(progress) = progress {
        let font = FontId::proportional(theme::SMALL);
        painter.text(centre, Align2::CENTER_CENTER, progress, font, theme::TEXT);
        return;
    }
    let line = Stroke::new(2.5, theme::TEXT);
    let at = |x: f32, y: f32| centre + vec2(x, y);
    painter.line_segment([at(0.0, -9.0), at(0.0, 3.0)], line);
    painter.line(vec![at(-5.0, -2.0), at(0.0, 3.5), at(5.0, -2.0)], line);
    painter.line(
        vec![at(-9.0, 4.0), at(-9.0, 9.0), at(9.0, 9.0), at(9.0, 4.0)],
        line,
    );
}
