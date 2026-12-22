//! The SeriousX logo, drawn with `egui` from the shapes of
//! `docs/design/logo.md`, which `app_icon` holds: a circle, red on the left
//! and green on the right, with "SX" in white strokes across the middle.

use egui::{Color32, Rect, Shape, Stroke};

use crate::app_icon::{CENTRE, GRID, RADIUS, S_CURVES, S_START, STROKE_WIDTH, X_STROKES, s_points};

const RED: Color32 = colour(crate::app_icon::RED);
const GREEN: Color32 = colour(crate::app_icon::GREEN);
const WHITE: Color32 = colour(crate::app_icon::WHITE);

/// Points along each half of the circle.
const HALF_CIRCLE_STEPS: usize = 64;

const fn colour([red, green, blue]: [u8; 3]) -> Color32 {
    Color32::from_rgb(red, green, blue)
}

/// Draws the logo in `rect`, which should be square.
pub(crate) fn paint(painter: &egui::Painter, rect: Rect) {
    painter.extend(shapes(rect));
}

/// The logo's shapes in `rect`, back to front.
fn shapes(rect: Rect) -> Vec<Shape> {
    let scale = rect.width().min(rect.height()) / GRID;
    let at = |(x, y): (f32, f32)| rect.min + egui::vec2(x, y) * scale;
    let stroke = Stroke::new(STROKE_WIDTH * scale, WHITE);
    let mut shapes = vec![
        // The whole circle green, then the left half red over it, so that
        // no seam shows between the halves.
        Shape::circle_filled(at(CENTRE), RADIUS * scale, GREEN),
        Shape::convex_polygon(
            left_half(CENTRE, RADIUS).into_iter().map(at).collect(),
            RED,
            Stroke::NONE,
        ),
        Shape::line(s_points().into_iter().map(at).collect(), stroke),
    ];
    for [from, to] in X_STROKES {
        shapes.push(Shape::line_segment([at(from), at(to)], stroke));
    }
    // Round ends: `egui`'s strokes end square.
    let ends = [S_START, S_CURVES[2][2]]
        .into_iter()
        .chain(X_STROKES.into_iter().flatten());
    for end in ends {
        shapes.push(Shape::circle_filled(at(end), stroke.width / 2.0, WHITE));
    }
    shapes
}

/// The points of the left half of the circle at `centre` with `radius`,
/// from the bottom, round the left, to the top.
pub(crate) fn left_half(centre: (f32, f32), radius: f32) -> Vec<(f32, f32)> {
    (0..=HALF_CIRCLE_STEPS)
        .map(|step| {
            let angle = std::f32::consts::FRAC_PI_2
                + std::f32::consts::PI * step as f32 / HALF_CIRCLE_STEPS as f32;
            (
                centre.0 + radius * angle.cos(),
                centre.1 + radius * angle.sin(),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use egui::Pos2;

    use super::*;

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
    }

    #[test]
    fn the_left_half_runs_from_the_bottom_round_the_left_to_the_top() {
        let half = left_half(CENTRE, RADIUS);

        assert!(close(half[0], (128.0, 248.0)));
        assert!(close(half[HALF_CIRCLE_STEPS / 2], (8.0, 128.0)));
        assert!(close(half[HALF_CIRCLE_STEPS], (128.0, 8.0)));
        assert!(half.iter().all(|point| point.0 <= 128.0 + 1e-3));
    }

    #[test]
    fn the_shapes_are_scaled_to_the_rect() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(128.0, 128.0));

        let Shape::Circle(circle) = &shapes(rect)[0] else {
            panic!("the first shape is the circle");
        };

        assert_eq!(circle.center, Pos2::new(74.0, 84.0));
        assert_eq!(circle.radius, 60.0);
        assert_eq!(circle.fill, GREEN);
    }
}
