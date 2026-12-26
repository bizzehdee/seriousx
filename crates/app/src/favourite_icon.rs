//! The star on the tile of a favourite game (#256), drawn by the client.

use std::f32::consts::TAU;

use egui::{Color32, CornerRadius, Mesh, Rect, pos2, vec2};

use crate::theme;

/// The badge's size and its distance from the tile's corner, in points, as
/// those of the marks at the other corners.
const BADGE: egui::Vec2 = vec2(44.0, 34.0);
const INSET: f32 = 8.0;
/// How far the star's points and the corners between them are from its
/// middle.
const POINT: f32 = 11.5;
const BETWEEN: f32 = 4.8;

/// Draws the badge at the bottom left of the tile at `tile`.
pub(crate) fn paint(painter: &egui::Painter, tile: Rect) {
    let badge = Rect::from_min_size(
        pos2(tile.left() + INSET, tile.bottom() - INSET - BADGE.y),
        BADGE,
    );
    painter.rect_filled(badge, CornerRadius::same(10), theme::GROUND);
    let centre = badge.center() + vec2(0.0, 1.0);
    // Triangles around the middle, as a star is not convex.
    let mut star = Mesh::default();
    let colour: Color32 = theme::TEXT;
    star.colored_vertex(centre, colour);
    for corner in 0..10_u32 {
        let angle = TAU * (corner as f32 / 10.0 - 0.25);
        let far = if corner % 2 == 0 { POINT } else { BETWEEN };
        star.colored_vertex(centre + far * vec2(angle.cos(), angle.sin()), colour);
        star.add_triangle(0, corner + 1, (corner + 1) % 10 + 1);
    }
    painter.add(star);
}
