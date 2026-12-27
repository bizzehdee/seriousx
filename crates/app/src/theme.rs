//! How every screen and panel looks (#221): the colours, sizes and fonts of
//! `docs/design/interface.md`, given to egui once, and the few controls and
//! frames that egui has no style for.

use std::sync::Arc;

use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, vec2};

use crate::{system_font, text};

/// The window, and panels over the video.
pub(crate) const GROUND: Color32 = Color32::from_rgb(0x12, 0x14, 0x17);
/// Panels, cards and rows.
pub(crate) const SURFACE: Color32 = Color32::from_rgb(0x1D, 0x21, 0x26);
/// Buttons, lists and the open section.
pub(crate) const RAISED: Color32 = Color32::from_rgb(0x2A, 0x30, 0x37);
/// The same, under the pointer.
pub(crate) const POINTED: Color32 = Color32::from_rgb(0x38, 0x40, 0x4A);
/// Text, the focus, and the main button's fill.
pub(crate) const TEXT: Color32 = Color32::from_rgb(0xF3, 0xF5, 0xF7);
/// Second lines, help and hints.
pub(crate) const QUIET: Color32 = Color32::from_rgb(0xA9, 0xB2, 0xBC);
/// Buttons that end something.
pub(crate) const DANGER: Color32 = Color32::from_rgb(0xB5, 0x1C, 0x31);
/// What is on, behind white text.
const CHOSEN: Color32 = Color32::from_rgb(0x16, 0x7A, 0x37);
/// A switch that is on.
const ON: Color32 = Color32::from_rgb(0x1F, 0xA6, 0x4A);
/// The dot beside "On".
pub(crate) const ON_SMALL: Color32 = Color32::from_rgb(0x2F, 0xCB, 0x63);
/// The dot of the recording badge, and the red half of the loading bar.
pub(crate) const RECORDING: Color32 = Color32::from_rgb(0xFF, 0x4D, 0x5E);

/// The size of small text; nothing is smaller.
pub(crate) const SMALL: f32 = 16.0;
/// The size of buttons and settings.
pub(crate) const BODY: f32 = 18.0;
/// The size of tabs and headings.
pub(crate) const HEADING: f32 = 20.0;
/// The size of a screen's title.
pub(crate) const TITLE: f32 = 30.0;
/// The size of the selected console's name.
pub(crate) const NAME: f32 = 44.0;

/// The height of a button.
pub(crate) const CONTROL: f32 = 44.0;
/// The corners of a button, a game's tile and a panel.
pub(crate) const BUTTON_CORNER: u8 = 8;
pub(crate) const TILE_CORNER: u8 = 10;
pub(crate) const PANEL_CORNER: u8 = 14;

/// How far outside its control the focus outline is, and how wide.
const FOCUS_GAP: f32 = 3.0;
const FOCUS_WIDTH: f32 = 3.0;

/// How much of a pressed control's colour gives way to Quiet text's.
const PRESS_WASH: f32 = 0.35;

/// The height of a slider, whose handle is 0.8 of it.
const SLIDER_HEIGHT: f32 = 28.0;

const SWITCH: egui::Vec2 = vec2(52.0, 28.0);

const REGULAR_FONT: &str = "open-sans";
const SEMIBOLD_FONT: &str = "open-sans-semibold";
const SYSTEM_FONT: &str = "system-monospace";

static REGULAR: &[u8] = include_bytes!("../data/fonts/OpenSans-Regular.ttf");
static SEMIBOLD: &[u8] = include_bytes!("../data/fonts/OpenSans-SemiBold.ttf");

/// The font of titles, headings and buttons.
fn semibold_family() -> FontFamily {
    FontFamily::Name(SEMIBOLD_FONT.into())
}

/// `text` in the semibold font at `size`.
pub(crate) fn semibold(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text).font(semibold_font(size))
}

/// The semibold font at `size`.
pub(crate) fn semibold_font(size: f32) -> FontId {
    FontId::new(size, semibold_family())
}

/// `facts` side by side as quiet text, in as many lines as they need.
pub(crate) fn facts(ui: &mut egui::Ui, facts: Vec<String>) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(28.0, 4.0);
        // Lines of text are not as high as buttons.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal_wrapped(|ui| {
            for fact in facts {
                ui.add(egui::Label::new(quiet(fact)).extend());
            }
        });
    });
}

/// `text` as a second line, help or a hint.
pub(crate) fn quiet(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).size(SMALL).color(QUIET)
}

/// A context with the fonts and the style of every screen.
pub(crate) fn new_context() -> egui::Context {
    let context = egui::Context::default();
    context.set_fonts(fonts());
    context.set_theme(egui::ThemePreference::Dark);
    context.all_styles_mut(style);
    context
}

/// Open Sans for text, and the system's monospace font for figures that
/// must not move and for the characters Open Sans lacks.
fn fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::empty();
    for (name, data) in [(REGULAR_FONT, REGULAR), (SEMIBOLD_FONT, SEMIBOLD)] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(egui::FontData::from_static(data)));
    }
    let mut system = Vec::new();
    match system_font::load_monospace_font() {
        Some((path, font)) => {
            tracing::debug!(font = %path.display(), "the system's monospace font found");
            fonts.font_data.insert(
                SYSTEM_FONT.to_owned(),
                Arc::new(egui::FontData::from_owned(font)),
            );
            system.push(SYSTEM_FONT.to_owned());
        }
        None => tracing::warn!("the system has no monospace font that the UI knows"),
    }
    let with_system = |name: &str| {
        let mut names = vec![name.to_owned()];
        names.extend(system.clone());
        names
    };
    let mut monospace = system.clone();
    monospace.push(REGULAR_FONT.to_owned());
    fonts
        .families
        .insert(FontFamily::Proportional, with_system(REGULAR_FONT));
    fonts
        .families
        .insert(semibold_family(), with_system(SEMIBOLD_FONT));
    fonts.families.insert(FontFamily::Monospace, monospace);
    fonts
}

fn style(style: &mut egui::Style) {
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(SMALL)),
        (TextStyle::Body, FontId::proportional(BODY)),
        (TextStyle::Monospace, FontId::monospace(SMALL)),
        (TextStyle::Button, FontId::new(BODY, semibold_family())),
        (TextStyle::Heading, FontId::new(TITLE, semibold_family())),
    ]
    .into();
    let spacing = &mut style.spacing;
    spacing.item_spacing = vec2(12.0, 6.0);
    spacing.button_padding = vec2(18.0, 8.0);
    spacing.interact_size = vec2(CONTROL, CONTROL);
    spacing.menu_margin = Margin::same(8);
    spacing.icon_width = 24.0;
    spacing.icon_width_inner = 14.0;
    spacing.slider_width = 160.0;
    spacing.slider_rail_height = 6.0;
    spacing.combo_height = 360.0;
    spacing.tooltip_width = 420.0;

    let visuals = &mut style.visuals;
    visuals.panel_fill = GROUND;
    visuals.window_fill = RAISED;
    visuals.window_stroke = Stroke::new(1.0, POINTED);
    visuals.window_corner_radius = CornerRadius::same(PANEL_CORNER);
    visuals.menu_corner_radius = CornerRadius::same(BUTTON_CORNER);
    visuals.extreme_bg_color = GROUND;
    visuals.weak_text_color = Some(QUIET);
    visuals.hyperlink_color = TEXT;
    visuals.selection.bg_fill = CHOSEN;
    visuals.selection.stroke = Stroke::new(1.0, TEXT);
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = egui::style::HandleShape::Circle;
    let widgets = &mut visuals.widgets;
    for (widget, fill) in [
        (&mut widgets.noninteractive, SURFACE),
        (&mut widgets.inactive, RAISED),
        (&mut widgets.hovered, POINTED),
        // What has the focus: the outline marks it, not its fill.
        (&mut widgets.active, RAISED),
        (&mut widgets.open, POINTED),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke = Stroke::new(2.0, TEXT);
        widget.corner_radius = CornerRadius::same(BUTTON_CORNER);
        widget.expansion = 0.0;
    }
}

/// Draws the outline of the control that has the focus, over everything:
/// the same for every control on every screen.
pub(crate) fn show_focus(context: &egui::Context) {
    let Some(control) = context
        .memory(|memory| memory.focused())
        .and_then(|id| context.read_response(id))
    else {
        return;
    };
    // Scrolled out of sight, or not drawn in this frame.
    if !control.interact_rect.is_positive() {
        return;
    }
    context
        .layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::unique("focus outline"),
        ))
        .rect_stroke(
            control.interact_rect.expand(FOCUS_GAP),
            CornerRadius::same(BUTTON_CORNER + 3),
            Stroke::new(FOCUS_WIDTH, TEXT),
            egui::StrokeKind::Outside,
        );
}

fn own_press_id() -> egui::Id {
    egui::Id::unique("own press")
}

/// Says that `control` shows a press on one of its parts, so that
/// [`show_press`] leaves it alone.
pub(crate) fn draws_own_press(control: &egui::Response) {
    control
        .ctx
        .data_mut(|data| data.insert_temp(own_press_id(), control.id));
}

/// `fill` as it looks while pressed.
pub(crate) fn pressed(fill: Color32) -> Color32 {
    fill.lerp_to_gamma(QUIET, PRESS_WASH)
}

/// Fills the whole window with the ground of the screens, for a window with
/// a strip that they keep clear of (#273).
pub(crate) fn fill_window(context: &egui::Context) {
    let window = context.input(egui::InputState::viewport_rect);
    // A painter of the context's own is cut to the safe area.
    egui::Painter::new(context.clone(), egui::LayerId::background(), window)
        .rect_filled(window, 0, GROUND);
}

/// Draws a light wash over the control that the pointer is held on, so
/// that every control answers a press at once (#242): it acts when the
/// button is let go. The style cannot, as it does not tell a control that
/// is pressed from one that has the focus, and a button with a fill of its
/// own ignores it.
pub(crate) fn show_press(context: &egui::Context) {
    // Only what is pressed counts as pointed at while a button is down.
    let pointed: Vec<egui::Id> =
        context.interaction_snapshot(|now| now.hovered.iter().copied().collect());
    let own = context.data(|data| data.get_temp::<egui::Id>(own_press_id()));
    for control in pointed
        .into_iter()
        .filter(|id| own != Some(*id))
        .filter_map(|id| context.read_response(id))
    {
        // The background of a floating panel or a list takes clicks too, to
        // come to the front; egui gives it this ID.
        let background = control.layer_id.id.with("move");
        // What is dragged, such as a slider, moves with the pointer.
        if control.id == background
            || !control.is_pointer_button_down_on()
            || !control.enabled()
            || !control.sense.senses_click()
            || control.sense.senses_drag()
            || !control.interact_rect.is_positive()
        {
            continue;
        }
        let corner = if control.interact_rect.height() > 2.0 * CONTROL {
            PANEL_CORNER
        } else {
            BUTTON_CORNER
        };
        context
            .layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::unique("press wash"),
            ))
            .rect_filled(
                control.interact_rect,
                corner,
                QUIET.gamma_multiply(PRESS_WASH),
            );
    }
}

/// The washes among `shapes`.
#[cfg(test)]
fn washes(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Rect> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.fill == QUIET.gamma_multiply(PRESS_WASH) => {
                Some(shape.rect)
            }
            _ => None,
        })
        .collect()
}

/// The button of the main thing a screen does.
pub(crate) fn main_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(semibold(text, BODY).color(GROUND)).fill(TEXT)
}

/// A button that ends something.
pub(crate) fn danger_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(semibold(text, BODY).color(Color32::WHITE)).fill(DANGER)
}

/// A panel over the video.
pub(crate) fn over_video() -> egui::Frame {
    egui::Frame::new()
        .fill(GROUND)
        .inner_margin(12)
        .corner_radius(PANEL_CORNER)
}

/// A slider for `value` in `range`, in steps of `step`, and beside it the
/// value, with `suffix`, which can be typed.
pub(crate) fn slider<Value: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut Value,
    range: std::ops::RangeInclusive<Value>,
    step: f64,
    suffix: &str,
) -> egui::Response {
    // Its handle is smaller than a button.
    let slider = ui
        .scope(|ui| {
            ui.spacing_mut().interact_size.y = SLIDER_HEIGHT;
            ui.add(
                egui::Slider::new(value, range.clone())
                    .step_by(step)
                    .show_value(false),
            )
        })
        .inner;
    let figure = ui.add(
        egui::DragValue::new(value)
            .range(range)
            .speed(step)
            .max_decimals(1)
            .suffix(suffix),
    );
    slider | figure
}

/// A row of small things, as high as `height` and no higher.
pub(crate) fn low_row<R>(
    ui: &mut egui::Ui,
    height: f32,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = height;
        ui.horizontal(contents).inner
    })
    .inner
}

/// A switch, with "On" or "Off" beside it, named `label` to a screen
/// reader. Its response says when it changed.
pub(crate) fn switch(ui: &mut egui::Ui, on: &mut bool, label: &str) -> egui::Response {
    let word = if *on {
        text::settings_on()
    } else {
        text::settings_off()
    };
    let galley = ui.painter().layout_no_wrap(
        word.to_owned(),
        FontId::proportional(BODY),
        ui.visuals().text_color(),
    );
    // As wide for "On" as for "Off", so that the row does not move.
    let size = vec2(40.0 + 10.0 + SWITCH.x, CONTROL);
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, label)
    });
    if ui.is_rect_visible(rect) {
        let track = egui::Rect::from_center_size(
            egui::pos2(rect.right() - SWITCH.x / 2.0, rect.center().y),
            SWITCH,
        );
        let painter = ui.painter();
        let word_at = egui::pos2(
            track.left() - 10.0 - galley.size().x,
            rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(word_at, galley, TEXT);
        painter.rect_filled(track, SWITCH.y / 2.0, if *on { ON } else { POINTED });
        let knob = if *on {
            track.right() - SWITCH.y / 2.0
        } else {
            track.left() + SWITCH.y / 2.0
        };
        painter.circle_filled(egui::pos2(knob, track.center().y), 10.0, Color32::WHITE);
    }
    response
}

/// Lays out `contents` in `rect`, over what is already drawn there, as the
/// inside of a card that is itself one control.
pub(crate) fn inside(ui: &mut egui::Ui, rect: egui::Rect, contents: impl FnOnce(&mut egui::Ui)) {
    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    inner.set_clip_rect(rect.expand(2.0).intersect(ui.clip_rect()));
    // A click on the text is the card's.
    inner.style_mut().interaction.selectable_labels = false;
    contents(&mut inner);
}

/// Frames of the UI for tests.
#[cfg(test)]
pub(crate) mod testing {
    /// Runs a frame of `draw` with `events` in a window of `size`. Gives
    /// the texts drawn, with their rectangles.
    pub(crate) fn frame(
        context: &egui::Context,
        size: egui::Vec2,
        events: Vec<egui::Event>,
        draw: impl FnMut(&mut egui::Ui),
    ) -> Vec<(String, egui::Rect)> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..egui::RawInput::default()
        };
        let mut output = context.run_ui(input, draw);
        // No painter takes the textures in a test.
        output.textures_delta.clear();
        let mut shapes: Vec<(egui::Rangef, egui::Shape)> = output
            .shapes
            .into_iter()
            .map(|c| (c.clip_rect.y_range(), c.shape))
            .collect();
        let mut texts = Vec::new();
        while let Some((seen, shape)) = shapes.pop() {
            match shape {
                egui::Shape::Vec(inner) => {
                    shapes.extend(inner.into_iter().map(|shape| (seen, shape)));
                }
                egui::Shape::Text(text) => {
                    let mut rect = text.galley.rect.translate(text.pos.to_vec2());
                    // What a list has scrolled out of sight takes no room.
                    rect.min.y = seen.clamp(rect.min.y);
                    rect.max.y = seen.clamp(rect.max.y);
                    texts.push((text.galley.text().to_owned(), rect));
                }
                _ => {}
            }
        }
        texts
    }

    /// Presses the pointer, in turn, on points all over a window of `size`
    /// with `draw`, and checks that controls look pressed and nothing that
    /// holds other controls does. Each press is let go outside the window,
    /// so that nothing is clicked.
    pub(crate) fn only_controls_look_pressed(
        size: egui::Vec2,
        mut draw: impl FnMut(&mut egui::Ui),
    ) {
        const STEP: egui::Vec2 = egui::vec2(48.0, 24.0);
        let context = super::new_context();
        let mut frame = |events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..egui::RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                draw(ui);
                super::show_press(ui.ctx());
            });
            output.textures_delta.clear();
            super::washes(&output.shapes)
        };
        // The first frames size the areas.
        for _ in 0..5 {
            frame(Vec::new());
        }
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let outside = egui::pos2(-100.0, -100.0);
        let mut found: Vec<egui::Rect> = Vec::new();
        for row in 0..(size.y / STEP.y) as usize {
            for column in 0..(size.x / STEP.x) as usize {
                let at = egui::pos2((column as f32 + 0.5) * STEP.x, (row as f32 + 0.5) * STEP.y);
                for rect in frame(vec![egui::Event::PointerMoved(at), button(at, true)]) {
                    if !found.contains(&rect) {
                        found.push(rect);
                    }
                }
                frame(vec![
                    egui::Event::PointerMoved(outside),
                    button(outside, false),
                ]);
            }
        }
        assert!(found.len() > 1, "the controls answer: {found:?}");
        for outer in &found {
            assert!(
                !found
                    .iter()
                    .any(|inner| inner != outer && outer.contains_rect(*inner)),
                "{outer:?} is no control"
            );
        }
    }

    /// A click on the first of `texts` that reads `wanted`.
    pub(crate) fn click_on(texts: &[(String, egui::Rect)], wanted: &str) -> Vec<egui::Event> {
        let at = texts
            .iter()
            .find(|(text, _)| text == wanted)
            .unwrap_or_else(|| panic!("{wanted:?} is not shown: {texts:?}"))
            .1
            .center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        vec![egui::Event::PointerMoved(at), button(true), button(false)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The relative luminance of `colour`, as WCAG 2 defines it.
    fn luminance(colour: Color32) -> f32 {
        let part = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(colour.r()) + 0.7152 * part(colour.g()) + 0.0722 * part(colour.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_can_be_read_on_every_background_it_is_drawn_on() {
        for (text, background) in [
            (TEXT, GROUND),
            (TEXT, SURFACE),
            (TEXT, RAISED),
            (TEXT, POINTED),
            (TEXT, CHOSEN),
            (QUIET, GROUND),
            (QUIET, SURFACE),
            (QUIET, RAISED),
            (GROUND, TEXT),
            (Color32::WHITE, DANGER),
        ] {
            let contrast = contrast(text, background);
            assert!(contrast >= 4.5, "{text:?} on {background:?}: {contrast}");
        }
    }

    /// Whether a frame of `draw` with `events` washes a pressed control.
    fn washed(
        context: &egui::Context,
        events: Vec<egui::Event>,
        mut draw: impl FnMut(&mut egui::Ui),
    ) -> bool {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(400.0, 300.0),
            )),
            events,
            ..egui::RawInput::default()
        };
        let mut output = context.run_ui(input, |ui| {
            draw(ui);
            show_press(ui.ctx());
        });
        output.textures_delta.clear();
        !washes(&output.shapes).is_empty()
    }

    #[test]
    fn a_control_answers_the_press_and_not_only_the_release() {
        type Control = fn(&mut egui::Ui) -> egui::Response;
        let controls: [(&str, Control, bool); 5] = [
            ("plain", |ui| ui.button("Play"), true),
            ("main", |ui| ui.add(main_button("Play")), true),
            ("danger", |ui| ui.add(danger_button("Play")), true),
            (
                "disabled",
                |ui| ui.add_enabled(false, main_button("Play")),
                false,
            ),
            (
                "own",
                |ui| {
                    let response = ui.button("Play");
                    draws_own_press(&response);
                    response
                },
                false,
            ),
        ];
        for (name, control, answers) in controls {
            let context = new_context();
            let mut at = egui::Pos2::ZERO;
            let mut clicked = false;
            let mut frame = |events| {
                let washed = washed(&context, events, |ui| {
                    let response = control(ui);
                    at = response.rect.center();
                    clicked = response.clicked();
                });
                (washed, at, clicked)
            };
            let (_, at, _) = frame(Vec::new());
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };

            let (pointed, ..) = frame(vec![egui::Event::PointerMoved(at)]);
            let (pressed, _, early) = frame(vec![button(true)]);
            let (released, _, clicked) = frame(vec![button(false)]);

            assert_eq!(
                (pointed, pressed, released),
                (false, answers, false),
                "{name}"
            );
            assert!(!early, "{name} acts on the release");
            assert_eq!(clicked, name != "disabled", "{name}");
        }
    }

    #[test]
    fn no_text_style_is_smaller_than_16_points() {
        let context = new_context();

        for (style, font) in &context.global_style().text_styles {
            assert!(font.size >= 16.0, "{style:?}: {}", font.size);
        }
    }

    #[test]
    fn both_weights_of_the_font_load_and_differ() {
        let context = new_context();
        let mut widths = Vec::new();
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            widths = [FontFamily::Proportional, semibold_family()]
                .into_iter()
                .map(|family| {
                    ui.painter()
                        .layout_no_wrap("Console".to_owned(), FontId::new(40.0, family), TEXT)
                        .size()
                        .x
                })
                .collect();
        });
        output.textures_delta.clear();

        assert!(widths[1] > widths[0], "{widths:?}");
    }

    #[test]
    fn a_click_on_the_switch_turns_it_on_and_off() {
        let context = new_context();
        let mut on = false;
        let mut frame = |events: Vec<egui::Event>, focus: bool| {
            let input = egui::RawInput {
                events,
                ..egui::RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                let response = switch(ui, &mut on, "Relay");
                if focus {
                    response.request_focus();
                }
            });
            output.textures_delta.clear();
            on
        };

        frame(Vec::new(), true);
        assert!(frame(
            crate::ui_pad::events_for_key(egui::Key::Enter),
            false
        ));
        assert!(!frame(
            crate::ui_pad::events_for_key(egui::Key::Enter),
            false
        ));
    }
}
