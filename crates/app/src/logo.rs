//! The SeriousX logo, drawn with `egui` from the shapes of
//! `docs/design/logo.md`: a circle, red on the left and green on the right,
//! with "SX" in white strokes across the middle. The numbers are on the
//! 256 by 256 grid of `docs/design/logo.svg`, which must agree with them.

use egui::{Color32, Rect, Shape, Stroke};

/// The grid that the shapes are given on.
const GRID: f32 = 256.0;
const CENTRE: (f32, f32) = (128.0, 128.0);
const RADIUS: f32 = 120.0;
const RED: Color32 = Color32::from_rgb(0xD7, 0x26, 0x3D);
const GREEN: Color32 = Color32::from_rgb(0x1F, 0xA6, 0x4A);
const WHITE: Color32 = Color32::WHITE;
const STROKE_WIDTH: f32 = 17.0;

/// The S: three cubic Bézier curves, each from the end of the last.
const S_START: (f32, f32) = (113.0, 92.0);
const S_CURVES: [[(f32, f32); 3]; 3] = [
    [(105.0, 80.0), (70.0, 79.0), (68.0, 102.0)],
    [(66.0, 124.0), (114.0, 120.0), (114.0, 146.0)],
    [(114.0, 172.0), (76.0, 176.0), (66.0, 162.0)],
];

/// The X: two straight strokes.
const X_STROKES: [[(f32, f32); 2]; 2] = [
    [(142.0, 84.0), (190.0, 172.0)],
    [(190.0, 84.0), (142.0, 172.0)],
];

/// Points along each curve of the S, and along each half of the circle.
const CURVE_STEPS: usize = 24;
const HALF_CIRCLE_STEPS: usize = 64;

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
fn left_half(centre: (f32, f32), radius: f32) -> Vec<(f32, f32)> {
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

/// The points along the S, from its top end to its bottom end.
fn s_points() -> Vec<(f32, f32)> {
    let mut points = vec![S_START];
    let mut from = S_START;
    for [c1, c2, to] in S_CURVES {
        for step in 1..=CURVE_STEPS {
            points.push(cubic(from, c1, c2, to, step as f32 / CURVE_STEPS as f32));
        }
        from = to;
    }
    points
}

/// The point at `t` on the cubic Bézier curve from `p0` to `p3`.
fn cubic(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
        a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
    )
}

#[cfg(test)]
mod tests {
    use egui::Pos2;

    use super::*;

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
    }

    #[test]
    fn the_s_runs_through_the_points_of_the_design() {
        let points = s_points();

        assert!(close(points[0], (113.0, 92.0)));
        assert!(close(points[CURVE_STEPS], (68.0, 102.0)));
        assert!(close(points[2 * CURVE_STEPS], (114.0, 146.0)));
        assert!(close(points[3 * CURVE_STEPS], (66.0, 162.0)));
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
