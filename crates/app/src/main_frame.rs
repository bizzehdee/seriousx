//! The frame of the main window (#221): the logo, the tabs and the
//! controller's battery above, and the controller's buttons beneath, with
//! the screen between them.

use egui::{Align, Layout, vec2};

use crate::{library_view::Tab, logo, text, theme};

/// The width under which a window has the narrow margins, in points.
const NARROW: f32 = 900.0;
const TOP: f32 = 24.0;
const HEADER: f32 = 48.0;
const LOGO: f32 = 40.0;
/// The space between the header and the screen.
const GAP: f32 = 24.0;
/// The most room that the account's name takes.
const ACCOUNT: f32 = 170.0;
/// The height of the line of the controller's buttons.
const HINTS: f32 = 48.0;

/// The keys that the controller's LB and RB are given to egui as.
pub(crate) const PREVIOUS_TAB: egui::Key = egui::Key::PageUp;
pub(crate) const NEXT_TAB: egui::Key = egui::Key::PageDown;

const TABS: [Tab; 5] = [
    Tab::Consoles,
    Tab::Library,
    Tab::Friends,
    Tab::Captures,
    Tab::Settings,
];

fn name(tab: Tab) -> &'static str {
    match tab {
        Tab::Consoles => text::tab_consoles(),
        Tab::Library => text::tab_library(),
        Tab::Friends => text::tab_friends(),
        Tab::Captures => text::tab_captures(),
        Tab::Settings => text::tab_settings(),
    }
}

/// A controller button, and what it does on the screen.
pub(crate) type Hint = (&'static str, &'static str);

/// The hints of the tabs, which every tab ends with.
pub(crate) fn tab_hints() -> [Hint; 2] {
    [
        ("LB", text::hint_previous_tab()),
        ("RB", text::hint_next_tab()),
    ]
}

/// What the header shows at the right, beside the tabs.
#[derive(Clone, Copy, Default)]
pub(crate) struct Corner<'a> {
    /// The text of the controller's battery (#217).
    pub(crate) battery: Option<&'a str>,
    /// The name of the account in use (#286).
    pub(crate) account: Option<&'a str>,
}

/// What the user chose in the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Chosen {
    Tab(Tab),
    /// The account, for the list of accounts.
    Account,
}

/// Draws the frame with the tab `open`, or without tabs, and `contents`
/// in it. Gives what the user chose, such as another tab, and what
/// `contents` gave.
pub(crate) fn show<R>(
    ui: &mut egui::Ui,
    open: Option<Tab>,
    corner: Corner<'_>,
    hints: &[Hint],
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> (Option<Chosen>, R) {
    let window = ui.max_rect();
    let side = if window.width() < NARROW { 24.0 } else { 56.0 };
    let whole = window.shrink2(vec2(side, 0.0));
    let header = egui::Rect::from_min_size(
        egui::pos2(whole.left(), whole.top() + TOP),
        vec2(whole.width(), HEADER),
    );
    let footer = egui::Rect::from_min_max(
        egui::pos2(whole.left(), whole.bottom() - HINTS - 8.0),
        egui::pos2(whole.right(), whole.bottom() - 8.0),
    );
    let middle = egui::Rect::from_min_max(
        egui::pos2(whole.left(), header.bottom() + GAP),
        egui::pos2(whole.right(), footer.top()),
    );
    let chosen = ui
        .scope_builder(
            egui::UiBuilder::new()
                .max_rect(header)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| show_header(ui, open, corner),
        )
        .inner;
    let given = ui
        .scope_builder(
            egui::UiBuilder::new()
                .max_rect(middle)
                .layout(Layout::top_down(Align::Min)),
            contents,
        )
        .inner;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(footer)
            .layout(Layout::right_to_left(Align::Center)),
        |ui| show_hints(ui, hints),
    );
    let by_key = || open.and_then(|open| tab_by_key(ui, open)).map(Chosen::Tab);
    let chosen = chosen.or_else(by_key);
    (
        chosen.filter(|to| open.map(Chosen::Tab) != Some(*to)),
        given,
    )
}

/// One of several tabs named `name`, underlined when it is `open`.
pub(crate) fn tab(ui: &mut egui::Ui, name: &str, size: f32, open: bool) -> egui::Response {
    let colour = if open { theme::TEXT } else { theme::QUIET };
    let button = ui.add(
        egui::Button::new(theme::semibold(name, size).color(colour))
            .fill(egui::Color32::TRANSPARENT)
            .min_size(vec2(0.0, theme::CONTROL)),
    );
    if open {
        let padding = ui.spacing().button_padding.x;
        let line = button.rect.shrink2(vec2(padding, 0.0));
        ui.painter().hline(
            line.x_range(),
            line.bottom(),
            egui::Stroke::new(3.0, theme::TEXT),
        );
    }
    button
}

fn show_header(ui: &mut egui::Ui, open: Option<Tab>, corner: Corner<'_>) -> Option<Chosen> {
    let (mark, _) = ui.allocate_exact_size(vec2(LOGO, LOGO), egui::Sense::hover());
    logo::paint(ui.painter(), mark);
    ui.add_space(8.0);
    let Some(open) = open else {
        ui.label(theme::semibold("SeriousX", theme::HEADING));
        return None;
    };
    // Five tabs and the battery have less room in a narrow window.
    let narrow = ui.max_rect().width() < NARROW;
    let padding = if narrow { 10.0 } else { 18.0 };
    ui.spacing_mut().button_padding.x = padding;
    if narrow {
        ui.spacing_mut().item_spacing.x = 4.0;
    }
    let mut chosen = None;
    for tab in TABS {
        let button = self::tab(ui, name(tab), theme::HEADING, tab == open);
        if button.clicked() {
            chosen = Some(Chosen::Tab(tab));
        }
    }
    // The tabs matter more where a language leaves no room for all, and then
    // the account, which the settings have too.
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if let Some(name) = corner.account
            && ui.available_width() >= ACCOUNT
        {
            let button = egui::Button::new(theme::semibold(name, theme::BODY))
                .fill(theme::SURFACE)
                .truncate();
            let button = ui.allocate_ui_with_layout(
                vec2(ACCOUNT, theme::CONTROL),
                Layout::right_to_left(Align::Center),
                |ui| ui.add(button),
            );
            let described = button.inner.on_hover_text(text::accounts_title());
            if described.clicked() {
                chosen = Some(Chosen::Account);
            }
            ui.add_space(8.0);
        }
        if let Some(battery) = corner.battery {
            let text = ui.painter().layout_no_wrap(
                battery.to_owned(),
                egui::FontId::proportional(theme::SMALL),
                theme::QUIET,
            );
            if text.size().x <= ui.available_width() {
                ui.label(text);
            }
        }
    });
    chosen
}

/// The tab that LB or RB, or their keys, go to from `open`; none past
/// either end, or while a list is open.
fn tab_by_key(ui: &egui::Ui, open: Tab) -> Option<Tab> {
    if egui::Popup::is_any_open(ui.ctx()) {
        return None;
    }
    let (previous, next) =
        ui.input(|input| (input.key_pressed(PREVIOUS_TAB), input.key_pressed(NEXT_TAB)));
    let at = TABS.iter().position(|tab| *tab == open)?;
    let to = match (previous, next) {
        (true, false) => at.checked_sub(1)?,
        (false, true) => at + 1,
        _ => return None,
    };
    TABS.get(to).copied()
}

/// Draws the hints, the last at the right.
fn show_hints(ui: &mut egui::Ui, hints: &[Hint]) {
    ui.spacing_mut().item_spacing.x = 8.0;
    for (button, does) in hints.iter().rev() {
        ui.label(theme::quiet(*does));
        let text = ui.painter().layout_no_wrap(
            (*button).to_owned(),
            egui::FontId::proportional(theme::SMALL),
            theme::TEXT,
        );
        let size = vec2((text.size().x + 14.0).max(26.0), 26.0);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter().rect_stroke(
            rect,
            13.0,
            egui::Stroke::new(2.0, theme::QUIET),
            egui::StrokeKind::Inside,
        );
        let at = rect.center() - text.size() / 2.0;
        ui.painter().galley(at, text, theme::TEXT);
        ui.add_space(20.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_pad::events_for_key;

    fn tab_after(open: Tab, events: Vec<egui::Event>) -> Option<Chosen> {
        let context = theme::new_context();
        let input = egui::RawInput {
            events,
            ..egui::RawInput::default()
        };
        let mut chosen = None;
        let mut output = context.run_ui(input, |ui| {
            chosen = show(ui, Some(open), Corner::default(), &tab_hints(), |_| ()).0;
        });
        output.textures_delta.clear();
        chosen
    }

    #[test]
    fn the_battery_shows_only_where_it_has_room_beside_the_tabs() {
        for (width, shown) in [(800.0, true), (560.0, false)] {
            let context = theme::new_context();
            let size = vec2(width, 600.0);
            let texts = theme::testing::frame(&context, size, Vec::new(), |ui| {
                show(
                    ui,
                    Some(Tab::Consoles),
                    Corner {
                        battery: Some("Controller 80 %"),
                        account: None,
                    },
                    &[],
                    |_| (),
                );
            });
            let battery = texts.iter().any(|(text, _)| text == "Controller 80 %");
            assert_eq!(battery, shown, "{width}");
        }
    }

    #[test]
    fn the_account_is_chosen_by_its_name_and_goes_before_the_battery() {
        let context = theme::new_context();
        let size = vec2(1280.0, 720.0);
        let mut chosen = None;
        let mut frame = |events, width: f32| {
            theme::testing::frame(&context, vec2(width, size.y), events, |ui| {
                let corner = Corner {
                    battery: Some("Controller 80 %"),
                    account: Some("Player"),
                };
                chosen = show(ui, Some(Tab::Consoles), corner, &[], |_| ())
                    .0
                    .or(chosen);
            })
        };
        let texts = frame(Vec::new(), size.x);
        let at = |wanted: &str| {
            let found = texts.iter().find(|(text, _)| text == wanted);
            found.unwrap_or_else(|| panic!("no {wanted}: {texts:?}")).1
        };
        assert!(at("Controller 80 %").right() < at("Player").left());

        frame(theme::testing::click_on(&texts, "Player"), size.x);
        // No room for either.
        assert!(
            !frame(Vec::new(), 560.0)
                .iter()
                .any(|(text, _)| text == "Player")
        );
        assert_eq!(chosen, Some(Chosen::Account));
    }

    #[test]
    fn the_bumpers_go_along_the_tabs_and_stop_at_the_ends() {
        for (open, key, to) in [
            (Tab::Consoles, NEXT_TAB, Some(Tab::Library)),
            (Tab::Library, NEXT_TAB, Some(Tab::Friends)),
            (Tab::Friends, NEXT_TAB, Some(Tab::Captures)),
            (Tab::Captures, NEXT_TAB, Some(Tab::Settings)),
            (Tab::Settings, NEXT_TAB, None),
            (Tab::Settings, PREVIOUS_TAB, Some(Tab::Captures)),
            (Tab::Consoles, PREVIOUS_TAB, None),
        ] {
            assert_eq!(
                tab_after(open, events_for_key(key)),
                to.map(Chosen::Tab),
                "{open:?} {key:?}"
            );
        }
        assert_eq!(tab_after(Tab::Library, Vec::new()), None);
    }
}
