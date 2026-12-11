//! An outline of an Xbox One controller, drawn with lines, whose buttons
//! are clicked to change what the controller's buttons send. No picture
//! and no logo: the body, the buttons, the triggers and the sticks are
//! shapes of the client's own.

use egui::{Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, vec2};
use seriousx_input::{ALL_BUTTONS, Button, ButtonMap};

/// A point in the layout's units.
type Point = (f32, f32);

/// The size of the layout, in its own units, which the drawing scales.
const LAYOUT: Vec2 = vec2(1000.0, 640.0);

/// The widest the outline is drawn, in points.
const MAX_WIDTH: f32 = 560.0;

/// The body's outline, through which a smooth closed curve is drawn.
const BODY: [(f32, f32); 20] = [
    (230.0, 95.0),
    (500.0, 118.0),
    (770.0, 95.0),
    (880.0, 130.0),
    (940.0, 260.0),
    (975.0, 430.0),
    (985.0, 540.0),
    (950.0, 610.0),
    (880.0, 620.0),
    (800.0, 560.0),
    (720.0, 470.0),
    (640.0, 440.0),
    (360.0, 440.0),
    (280.0, 470.0),
    (200.0, 560.0),
    (120.0, 620.0),
    (50.0, 610.0),
    (15.0, 540.0),
    (25.0, 430.0),
    (60.0, 260.0),
];

/// The triggers, drawn and not clickable.
const TRIGGERS: [(Point, Point, &str); 2] = [
    ((200.0, 8.0), (330.0, 48.0), "LT"),
    ((670.0, 8.0), (800.0, 48.0), "RT"),
];

/// The place of a clickable button in the layout.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Circle { centre: (f32, f32), radius: f32 },
    Box { min: (f32, f32), max: (f32, f32) },
}

/// Where each button is, in the layout.
fn place(button: Button) -> Place {
    let circle = |x, y, radius| Place::Circle {
        centre: (x, y),
        radius,
    };
    let dpad = |x: f32, y: f32, w: f32, h: f32| Place::Box {
        min: (x - w / 2.0, y - h / 2.0),
        max: (x + w / 2.0, y + h / 2.0),
    };
    match button {
        Button::A => circle(715.0, 290.0, 28.0),
        Button::B => circle(770.0, 235.0, 28.0),
        Button::X => circle(660.0, 235.0, 28.0),
        Button::Y => circle(715.0, 180.0, 28.0),
        Button::LeftShoulder => Place::Box {
            min: (170.0, 58.0),
            max: (360.0, 90.0),
        },
        Button::RightShoulder => Place::Box {
            min: (640.0, 58.0),
            max: (830.0, 90.0),
        },
        Button::View => circle(430.0, 235.0, 18.0),
        Button::Menu => circle(570.0, 235.0, 18.0),
        Button::Nexus => circle(500.0, 165.0, 30.0),
        Button::LeftThumb => circle(285.0, 235.0, 50.0),
        Button::RightThumb => circle(620.0, 355.0, 50.0),
        Button::DPadUp => dpad(380.0, 308.0, 36.0, 48.0),
        Button::DPadDown => dpad(380.0, 398.0, 36.0, 48.0),
        Button::DPadLeft => dpad(335.0, 353.0, 48.0, 36.0),
        Button::DPadRight => dpad(425.0, 353.0, 48.0, 36.0),
    }
}

/// The button as the outline and the settings name it.
pub(crate) fn label(button: Button) -> &'static str {
    match button {
        Button::A => "A",
        Button::B => "B",
        Button::X => "X",
        Button::Y => "Y",
        Button::LeftShoulder => "LB",
        Button::RightShoulder => "RB",
        Button::View => "View",
        Button::Menu => "Menu",
        Button::Nexus => "Guide",
        Button::LeftThumb => "Left stick",
        Button::RightThumb => "Right stick",
        Button::DPadUp => "Up",
        Button::DPadDown => "Down",
        Button::DPadLeft => "Left",
        Button::DPadRight => "Right",
    }
}

/// The button whose place holds `point`, in the layout's units.
fn hit(point: (f32, f32)) -> Option<Button> {
    ALL_BUTTONS.into_iter().find(|&button| match place(button) {
        Place::Circle { centre, radius } => {
            let (dx, dy) = (point.0 - centre.0, point.1 - centre.1);
            dx * dx + dy * dy <= radius * radius
        }
        Place::Box { min, max } => {
            (min.0..=max.0).contains(&point.0) && (min.1..=max.1).contains(&point.1)
        }
    })
}

/// A smooth closed curve through `points` (Catmull-Rom), as a line.
fn smooth_closed(points: &[Pos2]) -> Vec<Pos2> {
    const STEPS: usize = 8;
    let count = points.len();
    let mut curve = Vec::with_capacity(count * STEPS);
    for index in 0..count {
        let p0 = points[(index + count - 1) % count].to_vec2();
        let p1 = points[index].to_vec2();
        let p2 = points[(index + 1) % count].to_vec2();
        let p3 = points[(index + 2) % count].to_vec2();
        for step in 0..STEPS {
            let t = step as f32 / STEPS as f32;
            let (t2, t3) = (t * t, t * t * t);
            let point = 0.5
                * ((2.0 * p1)
                    + (p2 - p0) * t
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                    + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3);
            curve.push(point.to_pos2());
        }
    }
    curve
}

/// What the outline highlights and says, as the settings screen gives it.
pub(crate) struct Shown<'a> {
    pub(crate) map: &'a ButtonMap,
    /// The console button waiting for a controller button, if one is.
    pub(crate) waiting: Option<Button>,
    /// Whether clicks are taken.
    pub(crate) enabled: bool,
    /// The console button that the controller button just pressed sends.
    pub(crate) lit: Option<Button>,
}

/// Draws the outline in `ui` and gives the console button clicked.
pub(crate) fn show(ui: &mut egui::Ui, shown: &Shown<'_>) -> Option<Button> {
    let width = ui.available_width().min(MAX_WIDTH);
    let size = vec2(width, width * LAYOUT.y / LAYOUT.x);
    let sense = if shown.enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let scale = rect.width() / LAYOUT.x;
    let to_screen = |(x, y): (f32, f32)| rect.min + vec2(x, y) * scale;
    let to_layout = |point: Pos2| {
        let local = (point - rect.min) / scale;
        (local.x, local.y)
    };
    let hovered = response
        .hover_pos()
        .filter(|_| shown.enabled)
        .and_then(|point| hit(to_layout(point)));
    let visuals = ui.visuals();
    let line = Stroke::new(1.5, visuals.text_color());
    let faint = Stroke::new(1.0, visuals.weak_text_color());
    let accent = visuals.selection.bg_fill;
    let painter = ui.painter_at(rect);

    let body: Vec<Pos2> = BODY.iter().map(|&point| to_screen(point)).collect();
    painter.add(Shape::closed_line(smooth_closed(&body), line));
    for (min, max, text) in TRIGGERS {
        let area = Rect::from_min_max(to_screen(min), to_screen(max));
        painter.rect_stroke(area, 6.0 * scale, faint, StrokeKind::Inside);
        painter.text(
            area.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(14.0),
            visuals.weak_text_color(),
        );
    }
    // The sticks' rims, around their clickable caps.
    for button in [Button::LeftThumb, Button::RightThumb] {
        if let Place::Circle { centre, radius } = place(button) {
            painter.circle_stroke(to_screen(centre), (radius + 12.0) * scale, faint);
        }
    }

    for button in ALL_BUTTONS {
        let senders = shown.map.senders(button);
        let stroke = if senders.is_empty() { faint } else { line };
        let fill = if shown.lit == Some(button) {
            visuals.warn_fg_color.gamma_multiply(0.6)
        } else if shown.waiting == Some(button) {
            accent
        } else if hovered == Some(button) {
            visuals.widgets.hovered.bg_fill
        } else {
            Color32::TRANSPARENT
        };
        let (centre, below) = match place(button) {
            Place::Circle { centre, radius } => {
                painter.circle(to_screen(centre), radius * scale, fill, stroke);
                (to_screen(centre), (radius + 14.0) * scale)
            }
            Place::Box { min, max } => {
                let area = Rect::from_min_max(to_screen(min), to_screen(max));
                painter.rect(area, 4.0 * scale, fill, stroke, StrokeKind::Inside);
                (area.center(), area.height() / 2.0 + 14.0 * scale)
            }
        };
        let text_color = if senders.is_empty() {
            visuals.weak_text_color()
        } else {
            visuals.text_color()
        };
        painter.text(
            centre,
            egui::Align2::CENTER_CENTER,
            short_label(button),
            egui::FontId::proportional(13.0),
            text_color,
        );
        if senders != [button] && !senders.is_empty() {
            let names: Vec<_> = senders.iter().map(|&from| short_label(from)).collect();
            painter.text(
                centre + vec2(0.0, below),
                egui::Align2::CENTER_CENTER,
                format!("from {}", names.join("+")),
                egui::FontId::proportional(11.0),
                visuals.strong_text_color(),
            );
        }
    }
    response.clicked().then_some(hovered).flatten()
}

/// The text inside a button's shape.
fn short_label(button: Button) -> &'static str {
    match button {
        Button::LeftThumb => "LS",
        Button::RightThumb => "RS",
        Button::DPadUp => "Up",
        Button::DPadDown => "Dn",
        Button::DPadLeft => "Lt",
        Button::DPadRight => "Rt",
        other => label(other),
    }
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;

    fn centre(button: Button) -> (f32, f32) {
        match place(button) {
            Place::Circle { centre, .. } => centre,
            Place::Box { min, max } => ((min.0 + max.0) / 2.0, (min.1 + max.1) / 2.0),
        }
    }

    #[test]
    fn each_button_is_found_at_its_centre() {
        for button in ALL_BUTTONS {
            assert_eq!(hit(centre(button)), Some(button), "{button:?}");
        }
    }

    #[test]
    fn the_body_the_triggers_and_the_space_between_find_no_button() {
        assert_eq!(hit((500.0, 400.0)), None);
        assert_eq!(hit((265.0, 28.0)), None);
        assert_eq!(hit((900.0, 500.0)), None);
    }

    #[test]
    fn no_two_buttons_overlap_at_their_centres() {
        for button in ALL_BUTTONS {
            let others = ALL_BUTTONS
                .into_iter()
                .filter(|&other| other != button && hit(centre(button)) == Some(other))
                .count();
            assert_eq!(others, 0, "{button:?}");
        }
    }

    #[test]
    fn the_curve_has_points_through_the_whole_body() {
        let points: Vec<Pos2> = BODY.iter().map(|&(x, y)| pos2(x, y)).collect();
        let curve = smooth_closed(&points);

        assert_eq!(curve.len(), BODY.len() * 8);
        assert!(curve.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
    }
}
