//! The cloud on the tile of a game that can be played in Xbox Cloud Gaming
//! (#237), drawn by the client.

use egui::{CornerRadius, Rect, pos2, vec2};

use crate::theme;

/// The badge's size and its distance from the tile's corner, in points.
const BADGE: egui::Vec2 = vec2(44.0, 34.0);
const INSET: f32 = 8.0;

/// Draws the badge at the top right of the tile at `tile`.
pub(crate) fn paint(painter: &egui::Painter, tile: Rect) {
    let badge = Rect::from_min_size(
        pos2(tile.right() - INSET - BADGE.x, tile.top() + INSET),
        BADGE,
    );
    painter.rect_filled(badge, CornerRadius::same(10), theme::GROUND);
    // Three puffs on a flat base, around the badge's centre.
    let centre = badge.center() + vec2(0.0, 1.0);
    let puff = |x: f32, y: f32, radius: f32| {
        painter.circle_filled(centre + vec2(x, y), radius, theme::TEXT);
    };
    puff(-7.5, 3.0, 5.0);
    puff(-1.5, -2.5, 7.5);
    puff(7.0, 2.0, 6.0);
    painter.rect_filled(
        Rect::from_min_max(centre + vec2(-7.5, 0.0), centre + vec2(7.0, 8.0)),
        CornerRadius::ZERO,
        theme::TEXT,
    );
}
