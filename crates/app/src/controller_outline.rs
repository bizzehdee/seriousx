//! An outline of an Xbox controller, whose buttons are clicked to change
//! what the controller's buttons send. No picture and no logo: the body,
//! the buttons, the triggers and the sticks are shapes of the client's own.
//! The left half is laid out and the right half mirrors it.

use egui::{Color32, CornerRadius, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, vec2};
use seriousx_input::{
    ALL_BUTTONS, ALL_TARGETS, Button, ButtonMap, Direction, MouseButton, PadInput, PadMap,
    PadTarget, Stick,
};

use crate::{key_names, text, theme};

/// A point in the layout's units.
type Point = (f32, f32);

/// The size of the layout, in its own units, which the drawing scales.
const LAYOUT: Vec2 = vec2(1000.0, 640.0);

/// The widest the outline is drawn, in points.
const MAX_WIDTH: f32 = 1000.0;

/// How far a stick's name and its note are from the middle of its cap, in
/// points.
const NOTE_INSIDE: f32 = 11.0;

/// How thick the outline's lines are, in points.
const LINE: f32 = 2.0;

/// Where the left half of the body starts: the middle of its top edge.
const BODY_TOP: Point = (500.0, 108.0);

/// The left half of the body, from the middle of its top edge around the
/// grip to the middle of its bottom edge, as cubic curves: two control
/// points and the end of each.
const LEFT_BODY: [[Point; 3]; 7] = [
    [(460.0, 108.0), (420.0, 108.0), (390.0, 104.0)],
    [(360.0, 100.0), (335.0, 92.0), (300.0, 92.0)],
    [(230.0, 92.0), (165.0, 100.0), (130.0, 160.0)],
    [(80.0, 246.0), (40.0, 400.0), (30.0, 500.0)],
    [(21.0, 590.0), (60.0, 628.0), (105.0, 628.0)],
    [(160.0, 628.0), (190.0, 590.0), (225.0, 540.0)],
    [(255.0, 497.0), (290.0, 474.0), (345.0, 474.0)],
];

/// The left trigger and bumper, whose lower edges are behind what is
/// beneath them.
const LEFT_TRIGGER: (Point, Point) = ((205.0, 6.0), (325.0, 48.0));
const LEFT_BUMPER: (Point, Point) = ((165.0, 52.0), (365.0, 92.0));

/// How far a trigger or a bumper reaches behind what is beneath it, and
/// how round its upper corners are.
const TUCK: f32 = 40.0;
const TAB_CORNER: f32 = 20.0;

/// The middle of the D-pad, half the width of an arm, and how far an arm
/// reaches from the middle.
const DPAD: Point = (385.0, 360.0);
const DPAD_HALF: f32 = 21.0;
const DPAD_REACH: f32 = 68.0;

/// The place of a clickable button in the layout.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Circle {
        centre: (f32, f32),
        radius: f32,
    },
    Box {
        min: (f32, f32),
        max: (f32, f32),
    },
    /// A trigger or a bumper, which rises from behind the body.
    Tab {
        min: (f32, f32),
        max: (f32, f32),
    },
    /// An arm of the D-pad's cross.
    Arm {
        min: (f32, f32),
        max: (f32, f32),
    },
}

/// The place opposite `(min, max)`, on the right half.
fn mirrored((min, max): (Point, Point)) -> (Point, Point) {
    ((LAYOUT.x - max.0, min.1), (LAYOUT.x - min.0, max.1))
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
    let tab = |(min, max)| Place::Tab { min, max };
    let arm = |(x0, y0): Point, (x1, y1): Point| Place::Arm {
        min: (DPAD.0 + x0, DPAD.1 + y0),
        max: (DPAD.0 + x1, DPAD.1 + y1),
    };
    const HALF: f32 = DPAD_HALF;
    const REACH: f32 = DPAD_REACH;
    match button {
        Button::A => circle(730.0, 283.0, 29.0),
        Button::B => circle(788.0, 225.0, 29.0),
        Button::X => circle(672.0, 225.0, 29.0),
        Button::Y => circle(730.0, 167.0, 29.0),
        Button::LeftShoulder => tab(LEFT_BUMPER),
        Button::RightShoulder => tab(mirrored(LEFT_BUMPER)),
        Button::View => boxed(442.0, 235.0, 76.0, 40.0),
        Button::Menu => boxed(558.0, 235.0, 76.0, 40.0),
        Button::Nexus => circle(500.0, 166.0, 38.0),
        Button::LeftThumb => circle(270.0, 225.0, 50.0),
        Button::RightThumb => circle(615.0, 360.0, 50.0),
        Button::DPadUp => arm((-HALF, -REACH), (HALF, -HALF)),
        Button::DPadDown => arm((-HALF, HALF), (HALF, REACH)),
        Button::DPadLeft => arm((-REACH, -HALF), (-HALF, HALF)),
        Button::DPadRight => arm((HALF, -HALF), (REACH, HALF)),
    }
}

/// The arrow on an arm of the D-pad.
fn dpad_arrow(button: Button) -> Option<Direction> {
    match button {
        Button::DPadUp => Some(Direction::Up),
        Button::DPadDown => Some(Direction::Down),
        Button::DPadLeft => Some(Direction::Left),
        Button::DPadRight => Some(Direction::Right),
        _ => None,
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
        Button::View => text::controller_view(),
        Button::Menu => text::controller_menu(),
        Button::Nexus => text::controller_guide(),
        Button::LeftThumb => text::controller_left_stick(),
        Button::RightThumb => text::controller_right_stick(),
        Button::DPadUp => text::controller_up(),
        Button::DPadDown => text::controller_down(),
        Button::DPadLeft => text::controller_left(),
        Button::DPadRight => text::controller_right(),
    }
}

/// The button whose place holds `point`, in the layout's units.
#[cfg(test)]
fn hit(point: (f32, f32)) -> Option<Button> {
    ALL_BUTTONS
        .into_iter()
        .find(|&button| contains(place(button), point))
}

/// The left half of the body as a line, from the middle of its top edge
/// around the grip to the middle of its bottom edge.
fn left_body() -> Vec<Point> {
    const STEPS: usize = 16;
    let mut from = BODY_TOP;
    let mut line = vec![from];
    for [a, b, to] in LEFT_BODY {
        for step in 1..=STEPS {
            let t = step as f32 / STEPS as f32;
            let u = 1.0 - t;
            let along = |p0: f32, p1: f32, p2: f32, p3: f32| {
                u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3
            };
            line.push((along(from.0, a.0, b.0, to.0), along(from.1, a.1, b.1, to.1)));
        }
        from = to;
    }
    line.push((LAYOUT.x / 2.0, from.1));
    line
}

/// The whole body as a closed line: the left half, then its mirror.
fn body() -> Vec<Point> {
    let left = left_body();
    let right = left[1..left.len() - 1]
        .iter()
        .rev()
        .map(|&(x, y)| (LAYOUT.x - x, y));
    left.iter().copied().chain(right).collect()
}

/// The body filled with `colour`. The shape is not convex, so it is cut
/// into columns between its upper and its lower edge.
fn body_fill(colour: Color32, to_screen: impl Fn(Point) -> Pos2) -> Mesh {
    let left = left_body();
    let widest = (0..left.len())
        .min_by(|&a, &b| left[a].0.total_cmp(&left[b].0))
        .unwrap_or_default();
    // The upper and the lower edge, each from the grip to the middle.
    let upper: Vec<Point> = left[..=widest].iter().rev().copied().collect();
    let lower = &left[widest..];
    let mut across: Vec<f32> = left.iter().map(|point| point.0).collect();
    across.sort_by(f32::total_cmp);

    let mut mesh = Mesh::default();
    for mirror in [false, true] {
        let first = mesh.vertices.len() as u32;
        for &x in &across {
            for edge in [upper.as_slice(), lower] {
                let at = if mirror { LAYOUT.x - x } else { x };
                mesh.colored_vertex(to_screen((at, height(edge, x))), colour);
            }
        }
        for column in 0..across.len() as u32 - 1 {
            let at = first + 2 * column;
            mesh.add_triangle(at, at + 1, at + 2);
            mesh.add_triangle(at + 1, at + 2, at + 3);
        }
    }
    mesh
}

/// How far down `edge`, whose points go from left to right, is at `x`.
fn height(edge: &[Point], x: f32) -> f32 {
    let after = edge.partition_point(|point| point.0 < x);
    let to = edge[after.min(edge.len() - 1)];
    let from = edge[after.saturating_sub(1)];
    if to.0 - from.0 <= f32::EPSILON {
        return to.1;
    }
    from.1 + (to.1 - from.1) * ((x - from.0) / (to.0 - from.0)).clamp(0.0, 1.0)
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
                arrow: dpad_arrow(button),
                used: !senders.is_empty(),
                note: (senders != [button] && !senders.is_empty())
                    .then(|| text::controller_from(names.join("+"))),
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
                PadTarget::Button(button) => (short_label(button), dpad_arrow(button)),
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
    theme::draws_own_press(&response);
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
    let line = Stroke::new(LINE, visuals.text_color());
    let faint = Stroke::new(LINE, visuals.weak_text_color());
    let accent = visuals.selection.bg_fill;
    let painter = ui.painter_at(rect);
    let fill_of = |index: usize, part: &Part| {
        if part.lit {
            visuals.warn_fg_color.gamma_multiply(0.6)
        } else if part.waiting {
            accent
        } else if hovered == Some(index) {
            if response.is_pointer_button_down_on() {
                theme::pressed(theme::POINTED)
            } else {
                theme::POINTED
            }
        } else {
            theme::RAISED
        }
    };
    let area_of = |min, max| Rect::from_min_max(to_screen(min), to_screen(max));
    let draw_tab = |min: Point, max: Point, fill, stroke| {
        let corner = (TAB_CORNER * scale) as u8;
        let corners = CornerRadius {
            nw: corner,
            ne: corner,
            sw: 0,
            se: 0,
        };
        let area = area_of(min, (max.0, max.1 + TUCK));
        painter.rect(area, corners, fill, stroke, StrokeKind::Inside);
    };

    // What is behind first: the triggers, the bumpers, then the body.
    if !triggers_are_parts {
        for ((min, max), text) in [(LEFT_TRIGGER, "LT"), (mirrored(LEFT_TRIGGER), "RT")] {
            draw_tab(min, max, theme::SURFACE, faint);
            painter.text(
                area_of(min, max).center(),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(theme::SMALL),
                visuals.weak_text_color(),
            );
        }
    }
    let mut tabs: Vec<_> = parts
        .iter()
        .enumerate()
        .filter_map(|(index, part)| match part.place {
            Place::Tab { min, max } => Some((index, part, min, max)),
            _ => None,
        })
        .collect();
    tabs.sort_by(|a, b| a.2.1.total_cmp(&b.2.1));
    for (index, part, min, max) in tabs {
        let stroke = if part.used { line } else { faint };
        draw_tab(min, max, fill_of(index, part), stroke);
    }
    painter.add(Shape::mesh(body_fill(theme::SURFACE, to_screen)));
    let outline: Vec<Pos2> = body().into_iter().map(to_screen).collect();
    painter.add(Shape::closed_line(outline, line));

    // The sticks' rims, around their clickable caps.
    for button in [Button::LeftThumb, Button::RightThumb] {
        if let Place::Circle { centre, radius } = place(button) {
            let rim = (radius + 12.0) * scale;
            painter.circle(to_screen(centre), rim, theme::GROUND, faint);
        }
    }
    // The D-pad's cross: both bars with their line, then both without it,
    // which leaves the line around the cross alone.
    let bars = [(DPAD_HALF, DPAD_REACH), (DPAD_REACH, DPAD_HALF)]
        .map(|(x, y)| Rect::from_center_size(to_screen(DPAD), vec2(x, y) * 2.0 * scale));
    let corner = 6.0 * scale;
    for bar in bars {
        painter.rect(bar, corner, theme::RAISED, line, StrokeKind::Inside);
    }
    for bar in bars {
        painter.rect_filled(bar.shrink(LINE), corner - LINE / 2.0, theme::RAISED);
    }

    for (index, part) in parts.iter().enumerate() {
        let stroke = if part.used { line } else { faint };
        let fill = fill_of(index, part);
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
                let area = area_of(min, max);
                painter.rect(area, 8.0 * scale, fill, stroke, StrokeKind::Inside);
                area
            }
            // Drawn above, behind the body.
            Place::Tab { min, max } => area_of(min, max),
            Place::Arm { min, max } => {
                let area = area_of(min, max);
                painter.rect_filled(area.shrink(LINE), corner - LINE / 2.0, fill);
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
                    label_font(&painter, part.text, text_room(part.place, area)),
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

/// The width that the text of a part at `place`, which fills `area`, has
/// inside its line.
fn text_room(place: Place, area: Rect) -> f32 {
    let inside = area.width() - 2.0 * (LINE + 1.0);
    match place {
        // The circle is narrower at the top and the foot of the text.
        Place::Circle { .. } => {
            let half = theme::SMALL / 2.0;
            2.0 * ((inside / 2.0).powi(2) - half.powi(2)).max(0.0).sqrt()
        }
        _ => inside,
    }
}

/// The font for `text` in a part with `room` for it: that of small text, or
/// smaller where the picture is too small for that, as on a phone (#281).
fn label_font(painter: &egui::Painter, text: &str, room: f32) -> egui::FontId {
    let font = egui::FontId::proportional(theme::SMALL);
    let width = painter
        .layout_no_wrap(text.to_owned(), font.clone(), theme::TEXT)
        .size()
        .x;
    if width <= room {
        font
    } else {
        egui::FontId::proportional((theme::SMALL * room / width).max(1.0))
    }
}

/// A triangle in the middle of `area` pointing in `direction`.
fn arrow(area: Rect, direction: Direction) -> Vec<Pos2> {
    let side = area.width().min(area.height()) * 0.5;
    let area = Rect::from_center_size(area.center(), Vec2::splat(side));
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
    let tab = |(min, max)| Place::Tab { min, max };
    match target {
        PadTarget::Button(button) => place(button),
        PadTarget::LeftTrigger => tab(LEFT_TRIGGER),
        PadTarget::RightTrigger => tab(mirrored(LEFT_TRIGGER)),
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
        Place::Box { min, max } | Place::Tab { min, max } | Place::Arm { min, max } => {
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
        PadTarget::Stick(stick, direction) => match (stick, direction) {
            (Stick::Left, Direction::Up) => text::controller_left_stick_up(),
            (Stick::Left, Direction::Down) => text::controller_left_stick_down(),
            (Stick::Left, Direction::Left) => text::controller_left_stick_left(),
            (Stick::Left, Direction::Right) => text::controller_left_stick_right(),
            (Stick::Right, Direction::Up) => text::controller_right_stick_up(),
            (Stick::Right, Direction::Down) => text::controller_right_stick_down(),
            (Stick::Right, Direction::Left) => text::controller_right_stick_left(),
            (Stick::Right, Direction::Right) => text::controller_right_stick_right(),
        }
        .to_owned(),
    }
}

/// A key or mouse button as the settings name it.
pub(crate) fn input_label(input: &PadInput) -> String {
    match input {
        PadInput::Mouse(button) => match button {
            MouseButton::Left => text::controller_left_click(),
            MouseButton::Right => text::controller_right_click(),
            MouseButton::Middle => text::controller_middle_click(),
            MouseButton::Back => text::controller_back_click(),
            MouseButton::Forward => text::controller_forward_click(),
        }
        .to_owned(),
        PadInput::Key(name) => key_names::short(name),
    }
}

/// A key or mouse button as the outline's notes name it, shortly.
fn input_short_label(input: &PadInput) -> String {
    match input {
        PadInput::Mouse(button) => match button {
            MouseButton::Left => text::controller_left_click_short(),
            MouseButton::Right => text::controller_right_click_short(),
            MouseButton::Middle => text::controller_middle_click_short(),
            MouseButton::Back => text::controller_mouse_4(),
            MouseButton::Forward => text::controller_mouse_5(),
        }
        .to_owned(),
        PadInput::Key(name) => key_names::short(name),
    }
}

/// The text inside a button's shape.
fn short_label(button: Button) -> &'static str {
    match button {
        Button::LeftThumb => text::controller_left_stick_short(),
        Button::RightThumb => text::controller_right_stick_short(),
        Button::View => text::controller_view_short(),
        Button::DPadUp => text::controller_up_short(),
        Button::DPadDown => text::controller_down_short(),
        Button::DPadLeft => text::controller_left_short(),
        Button::DPadRight => text::controller_right_short(),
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
            Place::Box { min, max } | Place::Tab { min, max } | Place::Arm { min, max } => {
                ((min.0 + max.0) / 2.0, (min.1 + max.1) / 2.0)
            }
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
    fn the_text_of_each_button_is_inside_it_on_a_phone() {
        let map = ButtonMap::default();
        for language in text::Language::all() {
            text::show_in(language);
            // The room that a phone's page leaves the picture, and less.
            for width in [360.0, 440.0] {
                let context = theme::new_context();
                let mut origin = Pos2::ZERO;
                let mut scale = 1.0;
                let mut texts = Vec::new();
                for _ in 0..2 {
                    texts = theme::testing::frame(
                        &context,
                        vec2(width, 540.0),
                        Vec::new(),
                        &mut |ui: &mut egui::Ui| {
                            origin = ui.cursor().min;
                            scale = ui.available_width() / LAYOUT.x;
                            show(
                                ui,
                                &Shown {
                                    map: &map,
                                    waiting: None,
                                    enabled: true,
                                    lit: None,
                                },
                            );
                        },
                    );
                }
                for button in ALL_BUTTONS {
                    if dpad_arrow(button).is_some() {
                        continue;
                    }
                    let (min, max) = match place(button) {
                        Place::Circle {
                            centre: (x, y),
                            radius,
                        } => ((x - radius, y - radius), (x + radius, y + radius)),
                        Place::Box { min, max }
                        | Place::Tab { min, max }
                        | Place::Arm { min, max } => (min, max),
                    };
                    let label = short_label(button);
                    let (_, drawn) = texts.iter().find(|(text, _)| text == label).unwrap();
                    let left = origin.x + min.0 * scale;
                    let right = origin.x + max.0 * scale;
                    assert!(
                        left < drawn.left() && drawn.right() < right,
                        "{}: {label} at {drawn:?}, not in {left} to {right}",
                        language.tag()
                    );
                }
            }
        }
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
    fn a_press_shows_on_the_pressed_part_alone() {
        let context = theme::new_context();
        let map = ButtonMap::default();
        let mut origin = Pos2::ZERO;
        let mut scale = 1.0;
        let mut pressed_parts = |events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
                events,
                ..egui::RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                let room = ui.available_size();
                origin = ui.next_widget_position();
                scale = room.x.min(room.y * LAYOUT.x / LAYOUT.y).min(MAX_WIDTH) / LAYOUT.x;
                show(
                    ui,
                    &Shown {
                        map: &map,
                        waiting: None,
                        lit: None,
                        enabled: true,
                    },
                );
                theme::show_press(ui.ctx());
            });
            output.textures_delta.clear();
            let wash = output
                .shapes
                .iter()
                .filter(|clipped| matches!(&clipped.shape, Shape::Rect(_)))
                .filter(|clipped| clipped.shape.visual_bounding_rect().width() > 500.0 * scale)
                .count();
            let parts = output
                .shapes
                .iter()
                .filter(|clipped| {
                    matches!(&clipped.shape, Shape::Circle(circle)
                        if circle.fill == theme::pressed(theme::POINTED))
                })
                .count();
            let (x, y) = centre(Button::A);
            ((parts, wash), origin + vec2(x, y) * scale)
        };
        let (_, at) = pressed_parts(Vec::new());

        let (pointed, _) = pressed_parts(vec![egui::Event::PointerMoved(at)]);
        let (pressed, _) = pressed_parts(vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }]);

        assert_eq!((pointed, pressed), ((0, 0), (1, 0)));
    }

    fn pad_centre(target: PadTarget) -> (f32, f32) {
        match pad_place(target) {
            Place::Circle { centre, .. } => centre,
            Place::Box { min, max } | Place::Tab { min, max } | Place::Arm { min, max } => {
                ((min.0 + max.0) / 2.0, (min.1 + max.1) / 2.0)
            }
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
            _ => vec![],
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
    fn the_right_half_mirrors_the_left() {
        let body = body();
        for &(x, y) in &body {
            let opposite = (LAYOUT.x - x, y);
            assert!(
                body.iter()
                    .any(|p| (p.0 - opposite.0).abs() < 0.01 && (p.1 - opposite.1).abs() < 0.01),
                "nothing opposite {x}, {y}"
            );
        }

        let mirror = |button| {
            let (x, y) = centre(button);
            (LAYOUT.x - x, y)
        };
        assert_eq!(mirror(Button::LeftShoulder), centre(Button::RightShoulder));
        assert_eq!(mirror(Button::View), centre(Button::Menu));
        assert_eq!(centre(Button::Nexus).0, LAYOUT.x / 2.0);
        // The left stick is opposite the middle of A, B, X and Y, and the
        // right stick opposite the D-pad.
        let buttons = (centre(Button::Y).0, centre(Button::X).1);
        assert_eq!(mirror(Button::LeftThumb), buttons);
        assert_eq!(mirror(Button::RightThumb), DPAD);
        let (x, y) = pad_centre(PadTarget::LeftTrigger);
        assert_eq!((LAYOUT.x - x, y), pad_centre(PadTarget::RightTrigger));
    }

    #[test]
    fn the_body_is_inside_the_layout_and_its_fill_inside_the_body() {
        let body = body();
        let layout = Rect::from_min_size(Pos2::ZERO, LAYOUT);
        assert!(body.iter().all(|&(x, y)| layout.contains(pos2(x, y))));

        let bounds = Rect::from_points(&body.iter().map(|&(x, y)| pos2(x, y)).collect::<Vec<_>>());
        let fill = body_fill(Color32::WHITE, |(x, y)| pos2(x, y));
        assert!(fill.is_valid());
        assert_eq!(fill.calc_bounds(), bounds);
    }
}
