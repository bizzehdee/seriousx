//! The "Consoles" tab of the main window (#221): a panel for the selected
//! console, a card for each other one, and the games last played on the
//! selected console.

use egui::{Color32, Sense, Shape, Stroke, vec2};

use crate::{
    console_power::{POWERED_ON, PowerChange, STANDBY},
    library_view::LibraryView,
    logo,
    screens::{Action, ConsoleEntry},
    settings_screen, text, theme,
};

/// The key that the controller's X is given to egui as. It also turns a
/// console on.
pub(crate) const TURN_OFF_KEY: egui::Key = egui::Key::X;

const PANEL_HEIGHT: f32 = 268.0;
const GAP: f32 = 20.0;
/// The width of the other consoles' cards, on a wide window and a narrow.
const CARDS: f32 = 340.0;
const CARDS_NARROW: f32 = 240.0;
/// The panel is never narrower than this.
const PANEL_MIN: f32 = 420.0;

/// The dim colours of the split circle behind the selected console.
const RED_DIM: Color32 = Color32::from_rgb(0x35, 0x19, 0x1F);
const GREEN_DIM: Color32 = Color32::from_rgb(0x18, 0x30, 0x23);

/// The service's word `word`, such as "XboxSeriesX", as the picker shows
/// it: with a space before each capital that starts a word.
pub(crate) fn spaced(word: &str) -> String {
    let mut spaced = String::with_capacity(word.len() + 4);
    let mut before: Option<char> = None;
    for letter in word.chars() {
        if letter.is_uppercase() && before.is_some_and(char::is_lowercase) {
            spaced.push(' ');
        }
        spaced.push(letter);
        before = Some(letter);
    }
    spaced
}

/// The service's power state `word` as the picker shows it; one that no
/// reference names as the service gives it.
fn power_state(word: &str) -> String {
    match word {
        POWERED_ON => text::console_on().to_owned(),
        "Off" => text::console_off().to_owned(),
        STANDBY => text::console_standby().to_owned(),
        "SystemUpdate" => text::console_updating().to_owned(),
        "Unknown" => text::console_unknown().to_owned(),
        _ => spaced(word),
    }
}

/// The state of `entry` as the picker shows it. The service goes on
/// reporting the state of before for a while after a request (#228).
fn state(entry: &ConsoleEntry) -> String {
    match entry.change {
        PowerChange::NotAsked => power_state(&entry.power_state),
        PowerChange::TurningOff => text::console_turning_off().to_owned(),
        PowerChange::StillOn => text::console_still_on().to_owned(),
        PowerChange::TurningOn => text::console_turning_on().to_owned(),
        PowerChange::StillInStandby => text::console_still_in_standby().to_owned(),
    }
}

/// Whether `entry` is on, as far as the client knows, and not turning off.
fn is_on(entry: &ConsoleEntry) -> bool {
    entry.power_state == POWERED_ON && entry.change != PowerChange::TurningOff
}

/// Whether `entry` sleeps, so that it can be turned on, and is not turning
/// on already (#263). One that is off cannot be reached.
pub(crate) fn can_turn_on(entry: &ConsoleEntry) -> bool {
    entry.power_state == STANDBY && entry.change != PowerChange::TurningOn
}

/// The index of the console that the tab shows large.
fn selected(entries: &[ConsoleEntry], library: &LibraryView) -> usize {
    let id = library.console.as_deref();
    id.and_then(|id| entries.iter().position(|entry| entry.server_id == id))
        .unwrap_or(0)
}

/// What the controller's X does on that console, if anything.
pub(crate) fn power_hint(entries: &[ConsoleEntry], library: &LibraryView) -> Option<&'static str> {
    let entry = entries.get(selected(entries, library))?;
    if is_on(entry) {
        Some(text::hint_turn_off())
    } else {
        can_turn_on(entry).then(text::hint_turn_on)
    }
}

/// Draws the tab for the consoles `entries`, with the games of `library`.
/// Gives what the user did.
pub(crate) fn show(
    ui: &mut egui::Ui,
    entries: &[ConsoleEntry],
    library: &mut LibraryView,
) -> Option<Action> {
    let selected = selected(entries, library);
    let entry = entries.get(selected)?;
    let mut action = None;
    egui::ScrollArea::vertical()
        .id_salt("consoles")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let width = ui.available_width();
            let others = entries.len() - 1;
            let cards = match others {
                0 => 0.0,
                _ if width < 900.0 => CARDS_NARROW,
                _ => CARDS,
            };
            let side = others > 0 && width - cards - GAP >= PANEL_MIN;
            let panel = if side { width - cards - GAP } else { width };
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                action = show_selected(ui, entry, selected, panel);
                if side {
                    action = show_others(ui, entries, selected, cards).or(action.take());
                }
            });
            if others > 0 && !side {
                ui.add_space(GAP);
                action = show_others(ui, entries, selected, width).or(action.take());
            }
            if !library.games.is_empty() {
                ui.add_space(GAP);
                ui.label(theme::semibold(
                    text::console_last_played(&entry.name),
                    theme::HEADING,
                ));
                ui.add_space(8.0);
                if let Some(product_id) = library.show_last_played(ui) {
                    action = Some(Action::Launch {
                        server_id: entry.server_id.clone(),
                        product_id,
                    });
                }
            } else if let Some(line) = library.state_line() {
                ui.add_space(GAP);
                ui.label(theme::quiet(line));
            }
        });
    action
}

/// The panel of the selected console, `width` wide.
fn show_selected(
    ui: &mut egui::Ui,
    entry: &ConsoleEntry,
    index: usize,
    width: f32,
) -> Option<Action> {
    let (rect, _) = ui.allocate_exact_size(vec2(width, PANEL_HEIGHT), Sense::hover());
    ui.painter()
        .rect_filled(rect, theme::PANEL_CORNER, theme::SURFACE);
    paint_split_circle(ui, rect);
    let mut action = None;
    theme::inside(ui, rect.shrink(28.0), |ui| {
        show_state(ui, entry);
        ui.add(egui::Label::new(theme::semibold(&entry.name, theme::NAME)).truncate());
        ui.label(egui::RichText::new(spaced(&entry.console_type)).size(theme::BODY));
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let on = is_on(entry);
                let asked = on && asks_to_turn_off(ui, entry);
                if !asked
                    && ui
                        .add(
                            theme::main_button(text::button_play())
                                .min_size(vec2(130.0, theme::CONTROL)),
                        )
                        .clicked()
                {
                    action = Some(Action::Choose(index));
                }
                if on && turn_off_control(ui, entry) {
                    action = Some(Action::TurnOff(index));
                }
                // It does no harm, so it is not asked about.
                if can_turn_on(entry)
                    && (ui.button(text::button_turn_on()).clicked()
                        || ui.input(|input| input.key_pressed(TURN_OFF_KEY)))
                {
                    action = Some(Action::TurnOn(entry.server_id.clone()));
                }
            });
        });
    });
    action
}

/// The logo's circle, dim, cut off by the panel `rect`.
fn paint_split_circle(ui: &egui::Ui, rect: egui::Rect) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let radius = rect.height() * 0.78;
    let centre = egui::pos2(rect.right() - rect.height() * 0.63, rect.center().y);
    painter.circle_filled(centre, radius, GREEN_DIM);
    let half = logo::left_half((centre.x, centre.y), radius)
        .into_iter()
        .map(|(x, y)| egui::pos2(x, y))
        .collect();
    painter.add(Shape::convex_polygon(half, RED_DIM, Stroke::NONE));
}

/// The console's power state, with a dot that is full only when it is on.
fn show_state(ui: &mut egui::Ui, entry: &ConsoleEntry) {
    theme::low_row(ui, theme::SMALL + 6.0, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (dot, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
        if is_on(entry) {
            ui.painter()
                .circle_filled(dot.center(), 5.0, theme::ON_SMALL);
        } else {
            ui.painter()
                .circle_stroke(dot.center(), 4.0, Stroke::new(2.0, theme::QUIET));
        }
        ui.label(theme::quiet(state(entry)));
    });
}

/// The cards of every console but the one at `selected`, `width` wide.
/// Choosing one selects it.
fn show_others(
    ui: &mut egui::Ui,
    entries: &[ConsoleEntry],
    selected: usize,
    width: f32,
) -> Option<Action> {
    let mut action = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = GAP;
        for (_, entry) in entries
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != selected)
        {
            let size = vec2(width, (PANEL_HEIGHT - GAP) / 2.0);
            let (rect, card) = ui.allocate_exact_size(size, Sense::click());
            card.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &entry.name)
            });
            let fill = if card.hovered() {
                theme::RAISED
            } else {
                theme::SURFACE
            };
            ui.painter().rect_filled(rect, theme::PANEL_CORNER, fill);
            theme::inside(ui, rect.shrink2(vec2(24.0, 18.0)), |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add(egui::Label::new(theme::semibold(&entry.name, theme::HEADING)).truncate());
                ui.label(theme::quiet(spaced(&entry.console_type)));
                show_state(ui, entry);
            });
            if card.clicked() {
                action = Some(Action::LibraryConsole(entry.server_id.clone()));
            }
        }
    });
    action
}

fn asked_id() -> egui::Id {
    egui::Id::unique("turn-off asked")
}

/// Whether the question of `entry` shows. The controller's X asks it.
fn asks_to_turn_off(ui: &egui::Ui, entry: &ConsoleEntry) -> bool {
    if ui.input(|input| input.key_pressed(TURN_OFF_KEY)) {
        ui.data_mut(|data| data.insert_temp(asked_id(), entry.server_id.clone()));
    }
    ui.data(|data| data.get_temp::<String>(asked_id()))
        .as_deref()
        == Some(&entry.server_id)
}

/// A "Turn off" button for `entry` that asks first, in its place (#211).
/// True when the user confirms. Escape, or B on a controller, cancels.
fn turn_off_control(ui: &mut egui::Ui, entry: &ConsoleEntry) -> bool {
    if !asks_to_turn_off(ui, entry) {
        if ui.button(text::button_turn_off()).clicked() {
            ui.data_mut(|data| data.insert_temp(asked_id(), entry.server_id.clone()));
        }
        return false;
    }
    let escaped = settings_screen::back_pressed(ui);
    ui.label(text::console_turn_off_question(&entry.name));
    let confirmed = ui
        .add(theme::danger_button(text::button_turn_off()))
        .clicked()
        && !escaped;
    let cancelled = ui.button(text::button_cancel()).clicked() || escaped;
    if confirmed || cancelled {
        ui.data_mut(|data| data.remove::<String>(asked_id()));
    }
    confirmed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{theme::testing, ui_pad::events_for_key};

    fn powered(name: &str, power_state: &str) -> ConsoleEntry {
        ConsoleEntry {
            name: name.to_owned(),
            server_id: format!("{name}-id"),
            console_type: "XboxSeriesX".to_owned(),
            power_state: power_state.to_owned(),
            change: PowerChange::NotAsked,
        }
    }

    /// Runs a frame of the tab for `entries` with `events`. Gives its
    /// action and the texts drawn.
    fn frame(
        context: &egui::Context,
        entries: &[ConsoleEntry],
        library: &mut LibraryView,
        events: Vec<egui::Event>,
    ) -> (Option<Action>, Vec<(String, egui::Rect)>) {
        let mut action = None;
        let texts = testing::frame(context, vec2(1280.0, 720.0), events, |ui| {
            egui::CentralPanel::default().show(ui, |ui| action = show(ui, entries, library));
        });
        (action, texts)
    }

    fn has(texts: &[(String, egui::Rect)], wanted: &str) -> bool {
        texts.iter().any(|(text, _)| text == wanted)
    }

    #[test]
    fn the_services_words_are_spaced() {
        for (word, shown) in [
            ("XboxSeriesX", "Xbox Series X"),
            ("XboxOneS", "Xbox One S"),
            ("", ""),
        ] {
            assert_eq!(spaced(word), shown);
        }
    }

    #[test]
    fn a_power_state_that_the_client_does_not_know_is_spaced() {
        for (word, shown) in [
            ("On", "On"),
            ("Off", "Off"),
            ("ConnectedStandby", "Standby"),
            ("SystemUpdate", "System Update"),
            ("Unknown", "Unknown"),
            ("DeepSleep", "Deep Sleep"),
        ] {
            assert_eq!(power_state(word), shown);
        }
    }

    #[test]
    fn only_a_console_that_is_on_offers_to_turn_off() {
        let context = theme::new_context();
        let mut library = LibraryView::default();

        let on = [powered("Den", "On")];
        assert!(has(
            &frame(&context, &on, &mut library, Vec::new()).1,
            "Turn off"
        ));
        let off = [powered("Den", "ConnectedStandby")];
        let (action, texts) = frame(&context, &off, &mut library, events_for_key(TURN_OFF_KEY));
        assert_eq!(action, Some(Action::TurnOn("Den-id".to_owned())));
        assert!(!has(&texts, "Turn off"), "{texts:?}");
        assert!(has(&texts, "Play"), "{texts:?}");
    }

    #[test]
    fn only_a_console_in_standby_offers_to_turn_on() {
        let context = theme::new_context();
        let mut library = LibraryView::default();
        for (state, change, offered, shown) in [
            (STANDBY, PowerChange::NotAsked, true, "Standby"),
            (
                STANDBY,
                PowerChange::StillInStandby,
                true,
                "Still in standby",
            ),
            (STANDBY, PowerChange::TurningOn, false, "Turning on…"),
            ("On", PowerChange::NotAsked, false, "On"),
            ("Off", PowerChange::NotAsked, false, "Off"),
        ] {
            let entries = [ConsoleEntry {
                change,
                ..powered("Den", state)
            }];
            let (_, texts) = frame(&context, &entries, &mut library, Vec::new());
            assert!(has(&texts, shown) && has(&texts, "Play"), "{texts:?}");
            assert_eq!(has(&texts, "Turn on"), offered, "{state} {change:?}");
            let hint = power_hint(&entries, &library);
            assert_eq!(hint == Some("Turn on"), offered, "{state} {change:?}");
            let press = if offered {
                testing::click_on(&texts, "Turn on")
            } else {
                events_for_key(TURN_OFF_KEY)
            };
            let (action, _) = frame(&context, &entries, &mut library, press);
            let asks = action == Some(Action::TurnOn("Den-id".to_owned()));
            assert_eq!(asks, offered, "{state} {change:?}");
        }
    }

    #[test]
    fn a_console_asked_to_turn_off_says_so_until_it_is_still_on() {
        let context = theme::new_context();
        let mut library = LibraryView::default();
        let asked = |change| {
            [ConsoleEntry {
                change,
                ..powered("Den", "On")
            }]
        };

        let (_, texts) = frame(
            &context,
            &asked(PowerChange::TurningOff),
            &mut library,
            events_for_key(TURN_OFF_KEY),
        );
        assert!(has(&texts, "Turning off…"), "{texts:?}");
        assert!(has(&texts, "Play"), "{texts:?}");
        for gone in ["On", "Turn off", "Turn off Den?"] {
            assert!(!has(&texts, gone), "{gone}: {texts:?}");
        }

        let still = asked(PowerChange::StillOn);
        let (_, texts) = frame(&context, &still, &mut library, Vec::new());
        assert!(has(&texts, "Still reported as on"), "{texts:?}");
        assert!(has(&texts, "Turn off"), "{texts:?}");
    }

    #[test]
    fn x_asks_first_and_escape_cancels() {
        let context = theme::new_context();
        let mut library = LibraryView::default();
        let entries = [powered("Den", "On")];

        let (action, texts) = frame(
            &context,
            &entries,
            &mut library,
            events_for_key(TURN_OFF_KEY),
        );
        assert_eq!(action, None);
        assert!(has(&texts, "Turn off Den?"), "{texts:?}");
        let (action, _) = frame(
            &context,
            &entries,
            &mut library,
            events_for_key(egui::Key::Escape),
        );
        assert_eq!(action, None);
        let (_, texts) = frame(&context, &entries, &mut library, Vec::new());
        assert!(!has(&texts, "Turn off Den?"), "{texts:?}");
    }

    #[test]
    fn another_consoles_card_selects_it_and_play_starts_the_selected_one() {
        let context = theme::new_context();
        let mut library = LibraryView::default();
        let entries = [powered("Den", "On"), powered("Loft", "Off")];
        let (_, texts) = frame(&context, &entries, &mut library, Vec::new());
        let events = testing::click_on(&texts, "Loft");
        assert_eq!(
            frame(&context, &entries, &mut library, events).0,
            Some(Action::LibraryConsole("Loft-id".to_owned()))
        );
        library.console = Some("Loft-id".to_owned());
        let (_, texts) = frame(&context, &entries, &mut library, Vec::new());
        let events = testing::click_on(&texts, "Play");
        assert_eq!(
            frame(&context, &entries, &mut library, events).0,
            Some(Action::Choose(1))
        );
    }
}
