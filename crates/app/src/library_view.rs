//! The text::tab_library() tab of the main window (#212,
//! [record](../../../docs/decisions/library.md)): a console's games as a
//! grid of tiles, with their art, from the list kept on disk at once and
//! then from Xbox Live. Choosing a tile starts a session that launches the
//! game.

use std::{collections::HashMap, fs};

use crate::{
    console_library::Game,
    game_art,
    library_store::LibraryStore,
    screens::{Action, ConsoleEntry},
    text, theme,
};

/// The least width and height of a tile's picture, in points: a row's tiles
/// grow to fill it.
const TILE: f32 = 160.0;
/// The space between tiles.
const TILE_GAP: f32 = 20.0;
/// The height of the game's name beneath its picture.
const TILE_NAME: f32 = 32.0;
/// The space left at the right for the scroll bar.
const SCROLL_BAR: f32 = 14.0;

/// The share of the window's height that the overlay in a session takes
/// at most.
const OVERLAY_SHARE_OF_HEIGHT: f32 = 0.8;
/// The share of the window's width that it takes.
const OVERLAY_SHARE_OF_WIDTH: f32 = 0.8;

/// What came of a frame of the library over the video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Overlay {
    /// Still open.
    Open,
    /// Closed with text::button_close(), Escape or B.
    Closed,
    /// Closed by choosing the game of this product ID.
    Chosen(String),
}

/// The tabs of the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Tab {
    #[default]
    Consoles,
    Library,
    /// The settings, which are a screen of their own (#221).
    Settings,
}

/// What the library tab shows, kept across sessions.
#[derive(Default)]
pub(crate) struct LibraryView {
    /// The tab shown.
    pub(crate) tab: Tab,
    /// The server ID of the console whose games show.
    pub(crate) console: Option<String>,
    /// Its games, last played first.
    pub(crate) games: Vec<Game>,
    /// Whether Xbox Live is being asked.
    pub(crate) updating: bool,
    /// Why the last update failed.
    pub(crate) line: Option<&'static str>,
    store: Option<LibraryStore>,
    /// The art of each game by product ID, once read; none for a game
    /// without art.
    art: HashMap<String, Option<egui::TextureHandle>>,
}

/// How many tiles fit in a row `width` wide, and their size.
fn columns(width: f32) -> (usize, f32) {
    let columns = ((width + TILE_GAP) / (TILE + TILE_GAP)).floor().max(1.0);
    let size = (width - TILE_GAP * (columns - 1.0)) / columns;
    (columns as usize, size.floor().max(1.0))
}

/// The first letters of the first two words of `name`.
fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|word| word.chars().find(|letter| letter.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

impl LibraryView {
    /// A view whose art and kept games come from `store`.
    pub(crate) fn new(store: Option<LibraryStore>) -> Self {
        Self {
            store,
            ..Self::default()
        }
    }

    /// The console the tab opens on: the one shown before, else `last`,
    /// the last console connected, else the first of `entries`.
    pub(crate) fn console_to_show(
        &self,
        entries: &[ConsoleEntry],
        last: Option<&str>,
    ) -> Option<String> {
        let listed = |id: &str| entries.iter().any(|entry| entry.server_id == id);
        self.console
            .as_deref()
            .filter(|id| listed(id))
            .or(last.filter(|id| listed(id)))
            .or(entries.first().map(|entry| entry.server_id.as_str()))
            .map(str::to_owned)
    }

    /// Shows the console `server_id`'s kept games at once, while Xbox Live
    /// is asked for them.
    pub(crate) fn open(&mut self, server_id: &str) {
        if self.console.as_deref() != Some(server_id) {
            self.games.clear();
        }
        self.console = Some(server_id.to_owned());
        if let Some(store) = &self.store {
            self.games = store.games(server_id);
        }
        self.updating = true;
        self.line = None;
    }

    /// Takes what Xbox Live gave for the console `server_id`. Gives the
    /// games whose art is to be fetched; none when the answer is for
    /// another console or failed.
    pub(crate) fn listed(
        &mut self,
        server_id: &str,
        result: Result<Vec<Game>, crate::console_command::CommandError>,
    ) -> Option<Vec<Game>> {
        if self.console.as_deref() != Some(server_id) {
            return None;
        }
        self.updating = false;
        match result {
            Ok(games) => {
                self.games = games.clone();
                Some(games)
            }
            Err(error) => {
                self.line = Some(error.library_line());
                None
            }
        }
    }

    /// Reads the art again, as new art was kept.
    pub(crate) fn art_updated(&mut self) {
        self.art.clear();
    }

    /// Forgets the games and the art, as the library was cleared.
    pub(crate) fn cleared(&mut self) {
        self.games.clear();
        self.art.clear();
    }

    /// What the library waits for or why it shows no games; none when it
    /// has nothing to say.
    pub(crate) fn state_line(&self) -> Option<&'static str> {
        if self.updating {
            Some(text::library_updating())
        } else {
            self.line
                .or(self.games.is_empty().then_some(text::library_no_games()))
        }
    }

    /// Draws the tab for the consoles `entries`. Gives what the user did.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, entries: &[ConsoleEntry]) -> Option<Action> {
        let mut action = None;
        ui.horizontal(|ui| {
            ui.heading(text::tab_library());
            if let Some(line) = self.state_line() {
                ui.add_space(12.0);
                ui.label(theme::quiet(line));
            }
            if entries.len() > 1 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    action = self.console_list(ui, entries);
                    ui.label(theme::quiet(text::library_games_on()));
                });
            }
        });
        ui.add_space(14.0);
        let Some(server_id) = self.console.clone() else {
            return action;
        };
        self.grid(ui)
            .map(|product_id| Action::Launch {
                server_id,
                product_id,
            })
            .or(action)
    }

    /// The list that chooses the console whose games show.
    fn console_list(&self, ui: &mut egui::Ui, entries: &[ConsoleEntry]) -> Option<Action> {
        let mut shown = self.console.clone();
        let name = entries
            .iter()
            .find(|entry| Some(&entry.server_id) == shown.as_ref())
            .map_or("", |entry| entry.name.as_str());
        egui::ComboBox::from_id_salt("library console")
            .width(200.0)
            .selected_text(name)
            .show_ui(ui, |ui| {
                for entry in entries {
                    ui.selectable_value(&mut shown, Some(entry.server_id.clone()), &entry.name);
                }
            });
        (shown != self.console)
            .then_some(shown)
            .flatten()
            .map(Action::LibraryConsole)
    }

    /// Every game, in rows that fill the width. Gives the product ID of the
    /// one chosen.
    fn grid(&mut self, ui: &mut egui::Ui) -> Option<String> {
        let mut chosen = None;
        let games = self.games.clone();
        egui::ScrollArea::vertical()
            .id_salt("library")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let (columns, size) = columns(ui.available_width() - SCROLL_BAR);
                for row in games.chunks(columns) {
                    chosen = self.row(ui, row, size).or(chosen.take());
                    ui.add_space(TILE_GAP - ui.spacing().item_spacing.y);
                }
            });
        chosen
    }

    /// The games last played, one row of them. Gives the product ID of the
    /// one chosen.
    pub(crate) fn show_last_played(&mut self, ui: &mut egui::Ui) -> Option<String> {
        let (columns, size) = columns(ui.available_width());
        let games: Vec<Game> = self.games.iter().take(columns).cloned().collect();
        self.row(ui, &games, size)
    }

    fn row(&mut self, ui: &mut egui::Ui, games: &[Game], size: f32) -> Option<String> {
        let mut chosen = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = TILE_GAP;
            for game in games {
                if self.tile(ui, game, size) {
                    chosen = Some(game.product_id.clone());
                }
            }
        });
        chosen
    }

    /// Draws the library of the console shown over the video, in a
    /// session (#212). Gives what came of it.
    pub(crate) fn show_overlay(&mut self, ui: &egui::Ui) -> Overlay {
        let context = ui.ctx().clone();
        let window = context.content_rect().size();
        let size = egui::vec2(
            window.x * OVERLAY_SHARE_OF_WIDTH,
            window.y * OVERLAY_SHARE_OF_HEIGHT,
        );
        egui::Area::new(egui::Id::unique("session library"))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(&context, |ui| {
                theme::over_video()
                    .inner_margin(24)
                    .show(ui, |ui| {
                        // Escape, or B on a controller, closes it.
                        let mut outcome = if crate::settings_screen::back_pressed(ui) {
                            Overlay::Closed
                        } else {
                            Overlay::Open
                        };
                        ui.set_min_width(size.x);
                        ui.set_max_size(size);
                        ui.horizontal(|ui| {
                            ui.heading(text::tab_library());
                            if let Some(line) = self.state_line() {
                                ui.add_space(12.0);
                                ui.label(theme::quiet(line));
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button(text::button_close()).clicked() {
                                        outcome = Overlay::Closed;
                                    }
                                },
                            );
                        });
                        ui.add_space(14.0);
                        if let Some(product_id) = self.grid(ui) {
                            outcome = Overlay::Chosen(product_id);
                        }
                        outcome
                    })
                    .inner
            })
            .inner
    }

    /// One game's tile, `size` wide: its art, or its initials, with its
    /// name beneath. Every tile is the same size, so that the grid lines
    /// up (#224). True when chosen.
    fn tile(&mut self, ui: &mut egui::Ui, game: &Game, size: f32) -> bool {
        let texture = self.texture(ui.ctx(), &game.product_id);
        ui.allocate_ui_with_layout(
            egui::vec2(size, size + TILE_NAME),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_size(egui::vec2(size, size + TILE_NAME));
                let (rect, tile) =
                    ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::click());
                tile.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &game.name)
                });
                match &texture {
                    Some(texture) => egui::Image::new(texture)
                        .corner_radius(theme::TILE_CORNER)
                        .paint_at(ui, rect),
                    None => {
                        ui.painter()
                            .rect_filled(rect, theme::TILE_CORNER, theme::RAISED);
                        let text = ui.painter().layout_no_wrap(
                            initials(&game.name),
                            egui::FontId::proportional(size / 3.0),
                            theme::QUIET,
                        );
                        let at = rect.center() - text.size() / 2.0;
                        ui.painter().galley(at, text, theme::QUIET);
                    }
                }
                if tile.hovered() {
                    ui.painter().rect_stroke(
                        rect,
                        theme::TILE_CORNER,
                        egui::Stroke::new(2.0, theme::QUIET),
                        egui::StrokeKind::Inside,
                    );
                }
                ui.add(
                    egui::Label::new(theme::semibold(&game.name, theme::SMALL))
                        .selectable(false)
                        .truncate(),
                );
                tile.on_hover_text(&game.name).clicked()
            },
        )
        .inner
    }

    /// The art of the game `product_id`, read and decoded the first time.
    fn texture(
        &mut self,
        context: &egui::Context,
        product_id: &str,
    ) -> Option<egui::TextureHandle> {
        let store = &self.store;
        self.art
            .entry(product_id.to_owned())
            .or_insert_with(|| {
                let png = fs::read(store.as_ref()?.art_path(product_id)?).ok()?;
                let picture = game_art::decode(&png)?;
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [picture.width as usize, picture.height as usize],
                    &picture.rgba,
                );
                Some(context.load_texture(
                    format!("library art {product_id}"),
                    image,
                    egui::TextureOptions::LINEAR,
                ))
            })
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console_command::CommandError;

    fn entry(name: &str, server_id: &str) -> ConsoleEntry {
        ConsoleEntry {
            name: name.to_owned(),
            server_id: server_id.to_owned(),
            console_type: "XboxSeriesX".to_owned(),
            power_state: "On".to_owned(),
            turn_off: crate::console_power::TurnOff::NotAsked,
        }
    }

    fn game(product_id: &str, name: &str) -> Game {
        Game {
            product_id: product_id.to_owned(),
            title_id: 1,
            name: name.to_owned(),
            last_played: None,
            package: None,
        }
    }

    /// The texts drawn by a frame, with their rectangles.
    fn texts_of(output: egui::FullOutput) -> Vec<(String, egui::Rect)> {
        let mut shapes: Vec<egui::Shape> = output.shapes.into_iter().map(|c| c.shape).collect();
        let mut texts = Vec::new();
        while let Some(shape) = shapes.pop() {
            match shape {
                egui::Shape::Vec(inner) => shapes.extend(inner),
                egui::Shape::Text(text) => {
                    let rect = text.galley.rect.translate(text.pos.to_vec2());
                    texts.push((text.galley.text().to_owned(), rect));
                }
                _ => {}
            }
        }
        texts
    }

    /// Runs a frame of `view` for `entries` with `events`. Gives its
    /// action and the texts drawn, top to bottom and left to right.
    fn frame(
        context: &egui::Context,
        view: &mut LibraryView,
        entries: &[ConsoleEntry],
        events: Vec<egui::Event>,
    ) -> (Option<Action>, Vec<(String, egui::Rect)>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            events,
            ..egui::RawInput::default()
        };
        let mut action = None;
        let mut output = context.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| action = view.show(ui, entries));
        });
        output.textures_delta.clear();
        let mut texts = texts_of(output);
        texts.sort_by(|a, b| {
            (a.1.top(), a.1.left())
                .partial_cmp(&(b.1.top(), b.1.left()))
                .unwrap()
        });
        (action, texts)
    }

    /// A click at `at`: the pointer moves there, presses and lets go.
    fn click(at: egui::Pos2) -> Vec<egui::Event> {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        vec![egui::Event::PointerMoved(at), button(true), button(false)]
    }

    /// Clicks the first text `text` that `texts` shows.
    fn click_text(
        context: &egui::Context,
        view: &mut LibraryView,
        entries: &[ConsoleEntry],
        texts: &[(String, egui::Rect)],
        text: &str,
    ) -> Option<Action> {
        let rect = texts
            .iter()
            .find(|(shown, _)| shown == text)
            .unwrap_or_else(|| panic!("{text} is not shown: {texts:?}"))
            .1;
        // A tile's picture is above its name.
        let tile = view.games.iter().any(|game| game.name == text);
        let up = egui::vec2(0.0, if tile { 60.0 } else { 0.0 });
        frame(context, view, entries, click(rect.center() - up)).0
    }

    fn view_with(games: Vec<Game>) -> LibraryView {
        LibraryView {
            tab: Tab::Library,
            console: Some("CONSOLE1".to_owned()),
            games,
            ..LibraryView::default()
        }
    }

    #[test]
    fn a_press_on_the_background_over_the_video_shows_nothing() {
        let game = |name: &str| Game {
            product_id: name.to_owned(),
            title_id: 1,
            name: name.to_owned(),
            last_played: None,
            package: None,
        };
        let mut view = view_with(vec![game("One"), game("Two")]);

        theme::testing::only_controls_look_pressed(egui::vec2(1280.0, 720.0), |ui| {
            view.show_overlay(ui);
        });
    }

    #[test]
    fn the_games_show_in_order_and_a_tile_launches_its_game_on_the_console() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = view_with(vec![game("AAA111", "Newest"), game("BBB222", "Older")]);

        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        let names: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        let newest = names.iter().position(|name| *name == "Newest").unwrap();
        let older = names.iter().position(|name| *name == "Older").unwrap();
        assert!(newest < older, "{names:?}");
        assert!(
            !names.contains(&"Den"),
            "one console needs no selector: {names:?}"
        );

        let action = click_text(&context, &mut view, &entries, &texts, "Older");
        assert_eq!(
            action,
            Some(Action::Launch {
                server_id: "CONSOLE1".to_owned(),
                product_id: "BBB222".to_owned(),
            })
        );
    }

    #[test]
    fn with_several_consoles_another_can_be_shown() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1"), entry("Loft", "CONSOLE2")];
        let mut view = view_with(Vec::new());

        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert!(
            texts
                .iter()
                .any(|(text, _)| text == text::library_no_games()),
            "{texts:?}"
        );
        click_text(&context, &mut view, &entries, &texts, "Den");
        frame(&context, &mut view, &entries, Vec::new());
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        let other = click_text(&context, &mut view, &entries, &texts, "Loft");
        assert_eq!(other, Some(Action::LibraryConsole("CONSOLE2".to_owned())));
    }

    #[test]
    fn a_rows_tiles_fill_its_width() {
        for width in [200.0, 852.0, 1168.0, 1808.0] {
            let (count, size) = columns(width);
            let row = size * count as f32 + TILE_GAP * (count as f32 - 1.0);
            assert!(
                row <= width && width - row < count as f32 + 1.0,
                "{width}: {row}"
            );
            assert!(size >= TILE.min(width), "{width}: {size}");
        }
    }

    #[test]
    fn a_game_without_art_has_its_initials() {
        for (name, letters) in [
            ("Contoso Racing 4", "CR"),
            ("\u{2018}Quoted\u{2019} title", "QT"),
            ("one", "O"),
            ("", ""),
        ] {
            assert_eq!(initials(name), letters);
        }
    }

    #[test]
    fn the_console_to_show_is_the_one_before_then_the_last_then_the_first() {
        let entries = [entry("Den", "CONSOLE1"), entry("Loft", "CONSOLE2")];
        let mut view = LibraryView::default();
        assert_eq!(
            view.console_to_show(&entries, None).as_deref(),
            Some("CONSOLE1")
        );
        assert_eq!(
            view.console_to_show(&entries, Some("CONSOLE2")).as_deref(),
            Some("CONSOLE2")
        );
        assert_eq!(
            view.console_to_show(&entries, Some("GONE")).as_deref(),
            Some("CONSOLE1")
        );
        view.console = Some("CONSOLE2".to_owned());
        assert_eq!(
            view.console_to_show(&entries, Some("CONSOLE1")).as_deref(),
            Some("CONSOLE2")
        );
        assert_eq!(view.console_to_show(&[], None), None);
    }

    #[test]
    fn an_answer_for_the_console_shown_replaces_the_games_and_a_refusal_is_said() {
        let mut view = LibraryView::default();
        view.open("CONSOLE1");
        assert!(view.updating);

        assert_eq!(view.listed("CONSOLE2", Ok(vec![game("AAA111", "A")])), None);
        assert!(view.updating);
        assert_eq!(
            view.listed("CONSOLE1", Ok(vec![game("AAA111", "A")])),
            Some(vec![game("AAA111", "A")])
        );
        assert_eq!(view.games, [game("AAA111", "A")]);
        assert!(!view.updating);

        view.open("CONSOLE1");
        assert_eq!(view.listed("CONSOLE1", Err(CommandError::RemoteOff)), None);
        assert_eq!(view.line, Some(CommandError::RemoteOff.library_line()));
        assert_eq!(view.games, [game("AAA111", "A")], "the games shown stay");

        view.cleared();
        assert_eq!(view.games, []);
    }

    #[test]
    fn opening_reads_the_games_kept_for_the_console() {
        let folder =
            std::env::temp_dir().join(format!("seriousx-library-view-{}-open", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let store = LibraryStore::in_folder(folder.clone());
        store
            .save_games("CONSOLE1", &[game("AAA111", "Kept")])
            .unwrap();
        let mut view = LibraryView::new(Some(store));

        view.open("CONSOLE1");

        assert_eq!(view.games, [game("AAA111", "Kept")]);
        let _ = fs::remove_dir_all(&folder);
    }

    /// Runs a frame of `view` over the video with `events`. Gives what
    /// came of it and the texts drawn.
    fn overlay_frame(
        context: &egui::Context,
        view: &mut LibraryView,
        events: Vec<egui::Event>,
    ) -> (Overlay, Vec<(String, egui::Rect)>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            events,
            ..egui::RawInput::default()
        };
        let mut outcome = Overlay::Open;
        let mut output = context.run_ui(input, |ui| outcome = view.show_overlay(ui));
        output.textures_delta.clear();
        (outcome, texts_of(output))
    }

    #[test]
    fn the_library_over_the_video_launches_a_game_or_closes() {
        let context = theme::new_context();
        let mut view = view_with(vec![game("AAA111", "Contoso Racing")]);
        // A new area is drawn from its second frame, once its size is known.
        overlay_frame(&context, &mut view, Vec::new());
        let (outcome, texts) = overlay_frame(&context, &mut view, Vec::new());
        assert_eq!(outcome, Overlay::Open);
        // The picture is above the name.
        let at = |text: &str| {
            texts
                .iter()
                .filter(|(shown, _)| shown == text)
                .min_by(|a, b| a.1.top().total_cmp(&b.1.top()))
                .unwrap_or_else(|| panic!("{text} is not shown: {texts:?}"))
                .1
                .center()
        };
        let game_at = at("Contoso Racing") - egui::vec2(0.0, 60.0);
        let close_at = at("Close");

        let (outcome, _) = overlay_frame(&context, &mut view, click(game_at));
        assert_eq!(outcome, Overlay::Chosen("AAA111".to_owned()));
        let (outcome, _) = overlay_frame(&context, &mut view, click(close_at));
        assert_eq!(outcome, Overlay::Closed);
        let (outcome, _) = overlay_frame(
            &context,
            &mut view,
            crate::ui_pad::events_for_key(egui::Key::Escape),
        );
        assert_eq!(outcome, Overlay::Closed);
    }

    #[test]
    fn tiles_with_and_without_art_line_up() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let names = ["Short", "A much longer game name", "Mid", "X", "Five"];
        let mut view = view_with(
            names
                .iter()
                .enumerate()
                .map(|(index, name)| game(&format!("P{index}"), name))
                .collect(),
        );
        for index in [0, 2, 3] {
            let image = egui::ColorImage::from_rgba_unmultiplied([2, 2], &[255; 16]);
            let texture =
                context.load_texture(format!("art {index}"), image, egui::TextureOptions::LINEAR);
            view.art.insert(format!("P{index}"), Some(texture));
        }

        frame(&context, &mut view, &entries, Vec::new());
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        // The name beneath each tile: the lowest text with its name, as a
        // tile without art also shows its name on the tile.
        let labels: Vec<egui::Rect> = names
            .iter()
            .map(|name| {
                texts
                    .iter()
                    .filter(|(text, _)| text == name)
                    .map(|(_, rect)| *rect)
                    .max_by(|a, b| a.top().total_cmp(&b.top()))
                    .unwrap()
            })
            .collect();
        let tops: Vec<f32> = labels.iter().map(|rect| rect.top()).collect();
        assert!(tops.iter().all(|top| *top == tops[0]), "{tops:?}");
        let steps: Vec<f32> = labels
            .windows(2)
            .map(|pair| pair[1].left() - pair[0].left())
            .collect();
        assert!(steps.iter().all(|step| *step == steps[0]), "{steps:?}");
    }
}
