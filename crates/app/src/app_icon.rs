//! The SeriousX logo's shapes, from `docs/design/logo.md` on the 256 by 256
//! grid of `docs/design/logo.svg`, which must agree with them, and the logo
//! drawn into pixels for the program's icons (B28).
//!
//! Standard library only: the build script includes this file too, to embed
//! the icon in the Windows program.

/// The grid that the shapes are given on.
pub(crate) const GRID: f32 = 256.0;
pub(crate) const CENTRE: (f32, f32) = (128.0, 128.0);
pub(crate) const RADIUS: f32 = 120.0;
pub(crate) const RED: [u8; 3] = [0xD7, 0x26, 0x3D];
pub(crate) const GREEN: [u8; 3] = [0x1F, 0xA6, 0x4A];
pub(crate) const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];
pub(crate) const STROKE_WIDTH: f32 = 17.0;

/// The S: three cubic Bézier curves, each from the end of the last.
pub(crate) const S_START: (f32, f32) = (113.0, 92.0);
pub(crate) const S_CURVES: [[(f32, f32); 3]; 3] = [
    [(105.0, 80.0), (70.0, 79.0), (68.0, 102.0)],
    [(66.0, 124.0), (114.0, 120.0), (114.0, 146.0)],
    [(114.0, 172.0), (76.0, 176.0), (66.0, 162.0)],
];

/// The X: two straight strokes.
pub(crate) const X_STROKES: [[(f32, f32); 2]; 2] = [
    [(142.0, 84.0), (190.0, 172.0)],
    [(190.0, 84.0), (142.0, 172.0)],
];

/// A straight piece of a stroke, from one point on the grid to another.
type Segment = ((f32, f32), (f32, f32));

/// Points along each curve of the S.
pub(crate) const CURVE_STEPS: usize = 24;

/// The ID of the icon resource in the Windows program, which the build
/// script writes and the window loads.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "the build script and the Windows window use it")
)]
pub(crate) const RESOURCE_ID: u16 = 1;

/// The points along the S, from its top end to its bottom end.
pub(crate) fn s_points() -> Vec<(f32, f32)> {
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

/// The logo in `size` by `size` pixels, row by row from the top, four bytes
/// each: red, green, blue, and alpha, not premultiplied. A pixel's colour is
/// the average of a grid of samples inside it, so that the edges are smooth.
#[cfg_attr(
    not(any(test, target_os = "linux")),
    allow(dead_code, reason = "the build script and the X11 window use it")
)]
pub(crate) fn rgba(size: u32) -> Vec<u8> {
    // A small icon has few pixels to an edge, so it takes more samples.
    let samples: u32 = if size < 64 { 8 } else { 4 };
    let scale = GRID / size as f32;
    let segments: Vec<Segment> = s_points()
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .chain(X_STROKES.iter().map(|[from, to]| (*from, *to)))
        .collect();
    let half_width = STROKE_WIDTH / 2.0;
    let mut pixels = Vec::with_capacity(size as usize * size as usize * 4);
    for row in 0..size {
        for column in 0..size {
            let mut sum = [0u32; 3];
            let mut hits = 0u32;
            for sample_y in 0..samples {
                for sample_x in 0..samples {
                    let point = (
                        (column as f32 + (sample_x as f32 + 0.5) / samples as f32) * scale,
                        (row as f32 + (sample_y as f32 + 0.5) / samples as f32) * scale,
                    );
                    let Some(colour) = colour_at(point, &segments, half_width) else {
                        continue;
                    };
                    for (total, part) in sum.iter_mut().zip(colour) {
                        *total += u32::from(part);
                    }
                    hits += 1;
                }
            }
            let all = samples * samples;
            if hits == 0 {
                pixels.extend([0, 0, 0, 0]);
            } else {
                let average = |total: u32| ((total + hits / 2) / hits) as u8;
                pixels.extend([
                    average(sum[0]),
                    average(sum[1]),
                    average(sum[2]),
                    ((hits * 255 + all / 2) / all) as u8,
                ]);
            }
        }
    }
    pixels
}

/// The logo's colour at `point` on the grid, or `None` outside the circle.
/// The strokes lie inside the circle.
fn colour_at(point: (f32, f32), segments: &[Segment], half_width: f32) -> Option<[u8; 3]> {
    let (dx, dy) = (point.0 - CENTRE.0, point.1 - CENTRE.1);
    if dx * dx + dy * dy > RADIUS * RADIUS {
        return None;
    }
    let on_stroke = segments
        .iter()
        .any(|&(from, to)| distance_squared(point, from, to) <= half_width * half_width);
    Some(if on_stroke {
        WHITE
    } else if point.0 < CENTRE.0 {
        RED
    } else {
        GREEN
    })
}

/// The squared distance from `point` to the segment from `from` to `to`.
/// Measured to the nearest point of the segment, it gives strokes round ends
/// and joins.
fn distance_squared(point: (f32, f32), from: (f32, f32), to: (f32, f32)) -> f32 {
    let (sx, sy) = (to.0 - from.0, to.1 - from.1);
    let (px, py) = (point.0 - from.0, point.1 - from.1);
    let length_squared = sx * sx + sy * sy;
    let t = if length_squared > 0.0 {
        ((px * sx + py * sy) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (ex, ey) = (px - t * sx, py - t * sy);
    ex * ex + ey * ey
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: u32 = 64;

    /// The pixel at the grid's point `at`, in an icon of `SIZE`.
    fn pixel(pixels: &[u8], at: (f32, f32)) -> [u8; 4] {
        let scale = SIZE as f32 / GRID;
        let (column, row) = ((at.0 * scale) as usize, (at.1 * scale) as usize);
        let start = (row * SIZE as usize + column) * 4;
        pixels[start..start + 4].try_into().unwrap()
    }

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
    fn the_icon_has_four_bytes_for_each_pixel() {
        assert_eq!(rgba(SIZE).len(), (SIZE * SIZE * 4) as usize);
        assert_eq!(rgba(16).len(), 16 * 16 * 4);
    }

    #[test]
    fn the_corners_are_transparent() {
        let pixels = rgba(SIZE);

        for corner in [(1.0, 1.0), (254.0, 1.0), (1.0, 254.0), (254.0, 254.0)] {
            assert_eq!(pixel(&pixels, corner)[3], 0, "at {corner:?}");
        }
    }

    #[test]
    fn the_left_is_red_and_the_right_green_away_from_the_letters() {
        let pixels = rgba(SIZE);

        assert_eq!(pixel(&pixels, (40.0, 60.0)), [RED[0], RED[1], RED[2], 255]);
        assert_eq!(
            pixel(&pixels, (220.0, 128.0)),
            [GREEN[0], GREEN[1], GREEN[2], 255]
        );
    }

    #[test]
    fn the_letters_are_white() {
        let pixels = rgba(SIZE);

        // The crossing of the X, and the middle of the S's second curve.
        assert_eq!(pixel(&pixels, (166.0, 128.0)), [255, 255, 255, 255]);
        let middle = s_points()[CURVE_STEPS + CURVE_STEPS / 2];
        assert_eq!(pixel(&pixels, middle), [255, 255, 255, 255]);
    }

    #[test]
    fn the_circle_has_a_smooth_edge() {
        let pixels = rgba(SIZE);
        let mut edge = 0;
        for chunk in pixels.as_chunks::<4>().0 {
            if (1..255).contains(&chunk[3]) {
                edge += 1;
            }
        }

        // The circle's edge is about 2πr = 377 pixels long at this size,
        // and only the pixels it crosses are part-covered.
        assert!((100..400).contains(&edge), "{edge} part-covered pixels");
    }
}
