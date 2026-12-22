//! An outline of an Xbox One controller, drawn with lines, whose buttons
//! are clicked to change what the controller's buttons send. No picture
//! and no logo: the body, the buttons, the triggers and the sticks are
//! shapes of the client's own.

use egui::{Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, vec2};
use seriousx_input::{
    ALL_BUTTONS, ALL_TARGETS, Button, ButtonMap, Direction, MouseButton, PadInput, PadMap,
    PadTarget, Stick,
};

use crate::theme;

/// A point in the layout's units.
type Point = (f32, f32);

/// The size of the layout, in its own units, which the drawing scales.
const LAYOUT: Vec2 = vec2(1000.0, 640.0);

/// The widest the outline is drawn, in points.
const MAX_WIDTH: f32 = 1000.0;

/// How far a stick's name and its note are from the middle of its cap, in
/// points.
const NOTE_INSIDE: f32 = 11.0;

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
    (800.0, 575.0),
    (720.0, 500.0),
    (640.0, 468.0),
    (360.0, 468.0),
    (280.0, 500.0),
    (200.0, 575.0),
    (120.0, 620.0),
    (50.0, 610.0),
    (15.0, 540.0),
    (25.0, 430.0),
    (60.0, 260.0),
];

/// The triggers, drawn and not clickable but on the virtual pad's outline.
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
    let boxed = |x: f32, y: f32, w: f32, h: f32| Place::Box {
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
        Button::View => boxed(440.0, 235.0, 76.0, 40.0),
        Button::Menu => boxed(560.0, 235.0, 76.0, 40.0),
        Button::Nexus => circle(500.0, 168.0, 38.0),
        Button::LeftThumb => circle(285.0, 235.0, 50.0),
        Button::RightThumb => circle(620.0, 355.0, 50.0),
        Button::DPadUp => boxed(380.0, 308.0, 36.0, 48.0),
        Button::DPadDown => boxed(380.0, 398.0, 36.0, 48.0),
        Button::DPadLeft => boxed(335.0, 353.0, 48.0, 36.0),
        Button::DPadRight => boxed(425.0, 353.0, 48.0, 36.0),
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
#[cfg(test)]
fn hit(point: (f32, f32)) -> Option<Button> {
    ALL_BUTTONS
        .into_iter()
        .find(|&button| contains(place(button), point))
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

/// What the virtual pad's outline highlights and says (#202).
pub(crate) struct PadShown<'a> {
    pub(crate) map: &'a PadMap,
    /// The part waiting for a key or mouse button, if one is.
    pub(crate) waiting: Option<PadTarget>,
}

/// Where a part's note goes, beside its shape.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Below,
    Above,
    Left,
    Right,
    /// Inside the shape, under its text: a stick's cap.
    Inside,
}

/// One clickable part, as `draw` draws it.
struct Part {
    place: Place,
    /// The text inside, or an arrow in this direction.
    text: &'static str,
    arrow: Option<Direction>,
    /// Faint when nothing drives it.
    used: bool,
    note: Option<String>,
    side: Side,
    lit: bool,
    waiting: bool,
}

/// Draws the outline in `ui` and gives the console button clicked.
pub(crate) fn show(ui: &mut egui::Ui, shown: &Shown<'_>) -> Option<Button> {
    let parts: Vec<Part> = ALL_BUTTONS
        .into_iter()
        .map(|button| {
            let senders = shown.map.senders(button);
            let names: Vec<_> = senders.iter().map(|&from| short_label(from)).collect();
            Part {
                place: place(button),
                text: short_label(button),
                arrow: None,
                used: !senders.is_empty(),
                note: (senders != [button] && !senders.is_empty())
                    .then(|| format!("from {}", names.join("+"))),
                side: pad_side(PadTarget::Button(button)),
                lit: shown.lit == Some(button),
                waiting: shown.waiting == Some(button),
            }
        })
        .collect();
    draw(ui, &parts, shown.enabled, false).map(|index| ALL_BUTTONS[index])
}

/// Draws the virtual pad's outline in `ui`, with its triggers and the four
/// directions of each stick as parts, and gives the part clicked.
pub(crate) fn show_pad(ui: &mut egui::Ui, shown: &PadShown<'_>) -> Option<PadTarget> {
    let parts: Vec<Part> = ALL_TARGETS
        .into_iter()
        .map(|target| {
            let inputs = shown.map.inputs_of(target);
            let names: Vec<_> = inputs.iter().map(input_short_label).collect();
            let (text, arrow) = match target {
                PadTarget::Button(button) => (short_label(button), None),
                PadTarget::LeftTrigger => ("LT", None),
                PadTarget::RightTrigger => ("RT", None),
                PadTarget::Stick(_, direction) => ("", Some(direction)),
            };
            Part {
                place: pad_place(target),
                text,
                arrow,
                used: !inputs.is_empty(),
                note: (!inputs.is_empty()).then(|| names.join(" ")),
                side: pad_side(target),
                lit: false,
                waiting: shown.waiting == Some(target),
            }
        })
        .collect();
    draw(ui, &parts, true, true).map(|index| ALL_TARGETS[index])
}

/// Draws the body and `parts`, and gives the index of the part clicked.
/// The triggers are drawn as parts of their own when `triggers_are_parts`.
fn draw(
    ui: &mut egui::Ui,
    parts: &[Part],
    enabled: bool,
    triggers_are_parts: bool,
) -> Option<usize> {
    let room = ui.available_size();
    let width = room.x.min(room.y * LAYOUT.x / LAYOUT.y).min(MAX_WIDTH);
    let size = vec2(width, width * LAYOUT.y / LAYOUT.x);
    let sense = if enabled {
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
    let hovered = response.hover_pos().filter(|_| enabled).and_then(|point| {
        let point = to_layout(point);
        parts.iter().position(|part| contains(part.place, point))
    });
    let visuals = ui.visuals();
    let line = Stroke::new(1.5, visuals.text_color());
    let faint = Stroke::new(1.0, visuals.weak_text_color());
    let accent = visuals.selection.bg_fill;
    let painter = ui.painter_at(rect);

    let body: Vec<Pos2> = BODY.iter().map(|&point| to_screen(point)).collect();
    painter.add(Shape::closed_line(smooth_closed(&body), line));
    if !triggers_are_parts {
        for (min, max, text) in TRIGGERS {
            let area = Rect::from_min_max(to_screen(min), to_screen(max));
            painter.rect_stroke(area, 6.0 * scale, faint, StrokeKind::Inside);
            painter.text(
                area.center(),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(theme::SMALL),
                visuals.weak_text_color(),
            );
        }
    }
    // The sticks' rims, around their clickable caps.
    for button in [Button::LeftThumb, Button::RightThumb] {
        if let Place::Circle { centre, radius } = place(button) {
            painter.circle_stroke(to_screen(centre), (radius + 12.0) * scale, faint);
        }
    }

    for (index, part) in parts.iter().enumerate() {
        let stroke = if part.used { line } else { faint };
        let fill = if part.lit {
            visuals.warn_fg_color.gamma_multiply(0.6)
        } else if part.waiting {
            accent
        } else if hovered == Some(index) {
            visuals.widgets.hovered.bg_fill
        } else {
            Color32::TRANSPARENT
        };
        let text_color = if part.used {
            visuals.text_color()
        } else {
            visuals.weak_text_color()
        };
        let area = match part.place {
            Place::Circle { centre, radius } => {
                painter.circle(to_screen(centre), radius * scale, fill, stroke);
                Rect::from_center_size(to_screen(centre), Vec2::splat(2.0 * radius * scale))
            }
            Place::Box { min, max } => {
                let area = Rect::from_min_max(to_screen(min), to_screen(max));
                painter.rect(area, 4.0 * scale, fill, stroke, StrokeKind::Inside);
                area
            }
        };
        match part.arrow {
            Some(direction) => {
                painter.add(Shape::convex_polygon(
                    arrow(area, direction),
                    text_color,
                    Stroke::NONE,
                ));
            }
            None => {
                // Above the note that shares the shape.
                let up = match (&part.note, part.side) {
                    (Some(_), Side::Inside) => NOTE_INSIDE,
                    _ => 0.0,
                };
                painter.text(
                    area.center() - vec2(0.0, up),
                    egui::Align2::CENTER_CENTER,
                    part.text,
                    egui::FontId::proportional(theme::SMALL),
                    text_color,
                );
            }
        }
        if let Some(note) = &part.note {
            let gap = 8.0 * scale;
            let (at, align) = match part.side {
                Side::Below => (
                    area.center_bottom() + vec2(0.0, gap + 6.0 * scale),
                    egui::Align2::CENTER_CENTER,
                ),
                Side::Above => (
                    area.center_top() - vec2(0.0, gap + 6.0 * scale),
                    egui::Align2::CENTER_CENTER,
                ),
                Side::Left => (
                    area.left_center() - vec2(gap, 0.0),
                    egui::Align2::RIGHT_CENTER,
                ),
                Side::Right => (
                    area.right_center() + vec2(gap, 0.0),
                    egui::Align2::LEFT_CENTER,
                ),
                Side::Inside => (
                    area.center() + vec2(0.0, NOTE_INSIDE),
                    egui::Align2::CENTER_CENTER,
                ),
            };
            painter.text(
                at,
                align,
                note,
                egui::FontId::proportional(theme::SMALL),
                visuals.weak_text_color(),
            );
        }
    }
    response.clicked().then_some(hovered).flatten()
}

/// A triangle inside `area` pointing in `direction`.
fn arrow(area: Rect, direction: Direction) -> Vec<Pos2> {
    let area = area.shrink(area.width() * 0.25);
    let (top, bottom) = (area.center_top(), area.center_bottom());
    let (left, right) = (area.left_center(), area.right_center());
    match direction {
        Direction::Up => vec![top, area.right_bottom(), area.left_bottom()],
        Direction::Down => vec![area.left_top(), area.right_top(), bottom],
        Direction::Left => vec![left, area.right_top(), area.right_bottom()],
        Direction::Right => vec![area.left_top(), right, area.left_bottom()],
    }
}

/// How far each of a stick's arrows is from the stick's centre, and how
/// wide it is, in the layout's units.
const ARROW_DISTANCE: f32 = 82.0;
const ARROW_SIZE: f32 = 26.0;

/// Where each part of the virtual pad is, in the layout.
fn pad_place(target: PadTarget) -> Place {
    let trigger = |index: usize| {
        let (min, max, _) = TRIGGERS[index];
        Place::Box { min, max }
    };
    match target {
        PadTarget::Button(button) => place(button),
        PadTarget::LeftTrigger => trigger(0),
        PadTarget::RightTrigger => trigger(1),
        PadTarget::Stick(stick, direction) => {
            let cap = match stick {
                Stick::Left => Button::LeftThumb,
                Stick::Right => Button::RightThumb,
            };
            let Place::Circle { centre, .. } = place(cap) else {
                unreachable!("a stick's cap is a circle");
            };
            let (dx, dy) = match direction {
                Direction::Up => (0.0, -ARROW_DISTANCE),
                Direction::Down => (0.0, ARROW_DISTANCE),
                Direction::Left => (-ARROW_DISTANCE, 0.0),
                Direction::Right => (ARROW_DISTANCE, 0.0),
            };
            let (x, y) = (centre.0 + dx, centre.1 + dy);
            let half = ARROW_SIZE / 2.0;
            Place::Box {
                min: (x - half, y - half),
                max: (x + half, y + half),
            }
        }
    }
}

/// Where a part of the virtual pad has its note, away from its
/// neighbours.
fn pad_side(target: PadTarget) -> Side {
    match target {
        PadTarget::Stick(_, Direction::Up)
        | PadTarget::Stick(Stick::Left, Direction::Right)
        | PadTarget::Button(Button::DPadUp | Button::Y) => Side::Above,
        PadTarget::Stick(Stick::Right, Direction::Left | Direction::Right) => Side::Below,
        PadTarget::Stick(Stick::Left, Direction::Left)
        | PadTarget::Stick(_, Direction::Down)
        | PadTarget::Button(Button::DPadLeft | Button::LeftShoulder)
        | PadTarget::LeftTrigger => Side::Left,
        PadTarget::Button(Button::DPadRight | Button::RightShoulder | Button::A | Button::B)
        | PadTarget::RightTrigger => Side::Right,
        PadTarget::Button(Button::LeftThumb | Button::RightThumb) => Side::Inside,
        PadTarget::Button(_) => Side::Below,
    }
}

/// Whether `place` holds `point`, in the layout's units.
fn contains(place: Place, point: (f32, f32)) -> bool {
    match place {
        Place::Circle { centre, radius } => {
            let (dx, dy) = (point.0 - centre.0, point.1 - centre.1);
            dx * dx + dy * dy <= radius * radius
        }
        Place::Box { min, max } => {
            (min.0..=max.0).contains(&point.0) && (min.1..=max.1).contains(&point.1)
        }
    }
}

/// The part of the virtual pad whose place holds `point`.
#[cfg(test)]
fn pad_hit(point: (f32, f32)) -> Option<PadTarget> {
    ALL_TARGETS
        .into_iter()
        .find(|&target| contains(pad_place(target), point))
}

/// A part of the virtual pad as the settings name it.
pub(crate) fn pad_label(target: PadTarget) -> String {
    match target {
        PadTarget::Button(button) => label(button).to_owned(),
        PadTarget::LeftTrigger => "LT".to_owned(),
        PadTarget::RightTrigger => "RT".to_owned(),
        PadTarget::Stick(stick, direction) => {
            let stick = match stick {
                Stick::Left => "Left stick",
                Stick::Right => "Right stick",
            };
            let direction = match direction {
                Direction::Up => "up",
                Direction::Down => "down",
                Direction::Left => "left",
                Direction::Right => "right",
            };
            format!("{stick} {direction}")
        }
    }
}

/// A key or mouse button as the settings name it.
pub(crate) fn input_label(input: &PadInput) -> String {
    match input {
        PadInput::Mouse(button) => match button {
            MouseButton::Left => "Left click",
            MouseButton::Right => "Right click",
            MouseButton::Middle => "Middle click",
            MouseButton::Back => "Back button",
            MouseButton::Forward => "Forward button",
        }
        .to_owned(),
        PadInput::Key(name) => key_label(name),
    }
}

/// A key or mouse button as the outline's notes name it, shortly.
fn input_short_label(input: &PadInput) -> String {
    match input {
        PadInput::Mouse(button) => match button {
            MouseButton::Left => "LMB",
            MouseButton::Right => "RMB",
            MouseButton::Middle => "MMB",
            MouseButton::Back => "Mouse 4",
            MouseButton::Forward => "Mouse 5",
        }
        .to_owned(),
        PadInput::Key(name) => key_label(name),
    }
}

/// A key's W3C `code` name as a person names the key: `KeyW` as W,
/// `ArrowUp` as Up, `ShiftLeft` as LShift.
fn key_label(name: &str) -> String {
    for prefix in ["Key", "Digit", "Arrow"] {
        if let Some(rest) = name.strip_prefix(prefix) {
            return rest.to_owned();
        }
    }
    for (side, short) in [("Left", "L"), ("Right", "R")] {
        for modifier in ["Shift", "Control", "Alt"] {
            if name == format!("{modifier}{side}") {
                let modifier = if modifier == "Control" {
                    "Ctrl"
                } else {
                    modifier
                };
                return format!("{short}{modifier}");
            }
        }
    }
    match name {
        "Escape" => "Esc".to_owned(),
        other => other.replace("Numpad", "Num "),
    }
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

    fn pad_centre(target: PadTarget) -> (f32, f32) {
        match pad_place(target) {
            Place::Circle { centre, .. } => centre,
            Place::Box { min, max } => ((min.0 + max.0) / 2.0, (min.1 + max.1) / 2.0),
        }
    }

    #[test]
    fn each_part_of_the_pad_is_found_at_its_centre_and_alone() {
        for target in ALL_TARGETS {
            assert_eq!(pad_hit(pad_centre(target)), Some(target), "{target:?}");
            let others = ALL_TARGETS
                .into_iter()
                .filter(|&other| other != target && contains(pad_place(other), pad_centre(target)))
                .count();
            assert_eq!(others, 0, "{target:?}");
        }
    }

    #[test]
    fn no_arrow_of_the_pad_overlaps_another_part() {
        let corners = |place: Place| match place {
            Place::Box { min, max } => vec![min, max, (min.0, max.1), (max.0, min.1)],
            Place::Circle { .. } => vec![],
        };
        for stick in [Stick::Left, Stick::Right] {
            for direction in [
                Direction::Up,
                Direction::Down,
                Direction::Left,
                Direction::Right,
            ] {
                let arrow = PadTarget::Stick(stick, direction);
                for corner in corners(pad_place(arrow)) {
                    assert_eq!(pad_hit(corner), Some(arrow), "{arrow:?} at {corner:?}");
                }
            }
        }
    }

    #[test]
    fn keys_and_mouse_buttons_are_named_as_a_person_names_them() {
        assert_eq!(input_short_label(&PadInput::key("KeyW")), "W");
        assert_eq!(input_short_label(&PadInput::key("ArrowUp")), "Up");
        assert_eq!(input_short_label(&PadInput::key("ShiftLeft")), "LShift");
        assert_eq!(input_short_label(&PadInput::key("ControlRight")), "RCtrl");
        assert_eq!(input_short_label(&PadInput::key("Escape")), "Esc");
        assert_eq!(input_short_label(&PadInput::key("Numpad4")), "Num 4");
        assert_eq!(
            input_short_label(&PadInput::Mouse(MouseButton::Left)),
            "LMB"
        );
        assert_eq!(
            input_label(&PadInput::Mouse(MouseButton::Back)),
            "Back button"
        );
        assert_eq!(
            pad_label(PadTarget::Stick(Stick::Right, Direction::Left)),
            "Right stick left"
        );
    }

    #[test]
    fn the_curve_has_points_through_the_whole_body() {
        let points: Vec<Pos2> = BODY.iter().map(|&(x, y)| pos2(x, y)).collect();
        let curve = smooth_closed(&points);

        assert_eq!(curve.len(), BODY.len() * 8);
        assert!(curve.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
    }
}
