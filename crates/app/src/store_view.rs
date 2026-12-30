//! The store in "My library" (#292, [record](../../../docs/decisions/store.md)):
//! a search, the games found with what they cost, and the way to the page of
//! one on Xbox.com, where it can be bought (#293). The client itself never
//! sees a payment.
//!
//! What the user looks for and what was found are held in memory only, and
//! never logged.

use std::collections::HashMap;

use seriousx_signalling::is_product_id;

use crate::{
    capture_tiles::{self, Focus, Look, Shape, Tile},
    game_catalog::Price,
    library_view::SEARCH_KEY,
    price_tag::{self, Badge, PriceTag},
    settings_screen::back_pressed,
    store_country::StoreCountry,
    store_search::StoreGame,
    store_work::{StoreDone, StoreWanted},
    text, theme,
};

/// The width of the panel of one game.
const PANEL: f32 = 560.0;
/// The width of the search field, in points.
const SEARCH: f32 = 320.0;
/// The room for the button beside it.
const BESIDE_SEARCH: f32 = 160.0;
/// Where the browser shows every game of the store.
const ALL_GAMES: &str = "https://www.xbox.com/games/browse";
/// Where it shows one. The name before the ID is not looked at.
const ONE_GAME: &str = "https://www.xbox.com/games/store/x/";

/// The address of the page of the game `product_id`; none when that is no
/// product ID, so that nothing else can be put in an address.
fn page_of(product_id: &str) -> Option<String> {
    is_product_id(product_id).then(|| format!("{ONE_GAME}{product_id}"))
}

/// What the user has of a game of the store.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Has {
    /// Whether the account owns it, or it is on the console.
    pub(crate) owned: bool,
    /// Whether "My library" has it, also from the cloud.
    pub(crate) in_library: bool,
}

/// The game chosen, over the tiles.
struct Panel {
    game: StoreGame,
    /// Whether its first button still has to take the focus.
    focus: bool,
}

/// What a search gave.
#[derive(Default)]
enum Answer {
    /// Nothing was looked for yet.
    #[default]
    None,
    Asking,
    Found(Vec<StoreGame>),
    Failed,
}

/// What the store shows.
#[derive(Default)]
pub(crate) struct StoreView {
    /// The text in the field.
    text: String,
    /// What was looked for last, and the number of that search.
    looked_for: String,
    number: u64,
    answer: Answer,
    wanted: StoreWanted,
    /// The country whose prices show, once it is known.
    country: Option<StoreCountry>,
    /// The art of the games found, by its path; none for what could not be
    /// had.
    art: HashMap<String, Option<egui::TextureHandle>>,
    focus: Focus,
    /// Whether the field had the keyboard in the last frame.
    typing: bool,
    panel: Option<Panel>,
    /// The name of the account that the client uses, to tell it from the
    /// browser's.
    pub(crate) account: Option<String>,
    /// How far the user is on the way to a page in the browser and back.
    trip: Trip,
}

/// The way to a page in the browser and back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Trip {
    #[default]
    None,
    /// The page was opened, and the window is still in front.
    Opened,
    /// The window is not in front any more.
    Away,
}

impl StoreView {
    /// Shows the prices of `country`: those of another are asked for again.
    pub(crate) fn set_country(&mut self, country: StoreCountry) {
        if self.country.replace(country) != Some(country) && !matches!(self.answer, Answer::None) {
            self.look(self.looked_for.clone());
        }
    }

    /// Forgets everything but the country, as the user signed out.
    pub(crate) fn signed_out(&mut self) {
        *self = Self {
            country: self.country,
            // An answer still to come is to none of the next searches.
            number: self.number,
            ..Self::default()
        };
    }

    /// The search was given up, as a session starts.
    pub(crate) fn given_up(&mut self) {
        if matches!(self.answer, Answer::Asking) {
            self.answer = Answer::None;
        }
        self.wanted = StoreWanted::default();
    }

    /// Takes whether the window is in front. True once when the user comes
    /// back from a page that was opened: something may have been bought.
    pub(crate) fn came_back(&mut self, in_front: bool) -> bool {
        self.trip = match (self.trip, in_front) {
            (Trip::Opened, false) => Trip::Away,
            (Trip::Away, true) => {
                self.trip = Trip::None;
                return true;
            }
            (trip, _) => trip,
        };
        false
    }

    /// What is to be done, once.
    pub(crate) fn take_wanted(&mut self) -> StoreWanted {
        std::mem::take(&mut self.wanted)
    }

    /// Takes what was done.
    pub(crate) fn done(&mut self, context: &egui::Context, done: StoreDone) {
        match done {
            StoreDone::Found(number, found) if number == self.number => {
                // The field keeps the keyboard when the user types on.
                if self.text.trim() == self.looked_for
                    && found.as_ref().is_some_and(|games| !games.is_empty())
                {
                    self.focus.on_first();
                }
                self.answer = found.map_or(Answer::Failed, Answer::Found);
            }
            StoreDone::Found(..) => {}
            StoreDone::Art(path, picture) => {
                let texture = picture.map(|picture| {
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [picture.width as usize, picture.height as usize],
                        &picture.rgba,
                    );
                    context.load_texture("store art", image, egui::TextureOptions::LINEAR)
                });
                self.art.insert(path, texture);
            }
        }
    }

    /// Asks for games like `text`; nothing for an empty one.
    fn look(&mut self, text: String) {
        let Some(country) = self.country.filter(|_| !text.is_empty()) else {
            return;
        };
        self.number += 1;
        self.answer = Answer::Asking;
        self.art.clear();
        self.panel = None;
        self.focus = Focus::default();
        self.wanted.search = Some((self.number, text.clone(), country));
        self.looked_for = text;
    }

    /// Draws the store; `has` says what the user has of a game. Gives the
    /// product ID of the game to show in the library.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, has: impl Fn(&str) -> Has) -> Option<String> {
        self.wanted.art.clear();
        self.search_row(ui);
        let line = match &self.answer {
            Answer::None => Some(text::store_none_yet()),
            Answer::Asking => Some(text::store_asking()),
            Answer::Failed => Some(text::store_failed()),
            Answer::Found(games) if games.is_empty() => Some(text::store_nothing()),
            Answer::Found(_) => None,
        };
        if let Some(line) = line {
            ui.add_space(14.0);
            ui.add(egui::Label::new(line).wrap());
        }
        if let (Answer::None, Some(country)) = (&self.answer, self.country) {
            ui.add_space(4.0);
            ui.add(egui::Label::new(theme::quiet(text::store_prices_of(country.name()))).wrap());
        }
        if matches!(&self.answer, Answer::Failed)
            || matches!(&self.answer, Answer::Found(games) if games.is_empty())
        {
            ui.add_space(8.0);
            if ui.button(text::store_open_xbox()).clicked() {
                self.open(ui, ALL_GAMES);
            }
        }
        ui.add_space(14.0);
        self.tiles(ui, &has);
        self.show_panel(ui, &has)
    }

    /// The field and the button that starts the search. Ctrl+F, or Y on a
    /// controller, goes to the field.
    fn search_row(&mut self, ui: &mut egui::Ui) {
        let find = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::F);
        let to_field = self.panel.is_none()
            && (ui.input_mut(|input| input.consume_shortcut(&find))
                || ui.input(|input| input.key_pressed(SEARCH_KEY)));
        let entered = self.typing && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let pressed = ui.horizontal(|ui| {
            let width = (ui.available_width() - BESIDE_SEARCH).clamp(SEARCH / 2.0, SEARCH);
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.text)
                    .id(egui::Id::unique("store search"))
                    .hint_text(text::store_search())
                    .background_color(theme::RAISED)
                    .desired_width(width),
            );
            field.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, text::store_search())
            });
            if to_field {
                field.request_focus();
            }
            self.typing = field.has_focus();
            let pressed = ui.button(text::store_look()).clicked();
            // Said in full until something is looked for.
            if let (Some(country), false) = (self.country, matches!(self.answer, Answer::None)) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let line = theme::quiet(text::store_prices(country.name()));
                    ui.add(egui::Label::new(line).truncate());
                });
            }
            pressed
        });
        if pressed.inner || entered {
            self.look(self.text.trim().to_owned());
            ui.ctx().request_repaint();
        }
    }

    fn tiles(&mut self, ui: &mut egui::Ui, has: &impl Fn(&str) -> Has) {
        let Answer::Found(games) = &self.answer else {
            return;
        };
        let (art, wanted) = (&self.art, &mut self.wanted.art);
        let tile = |index: usize| {
            let game = &games[index];
            let look = match game.art.as_ref().map(|path| (path, art.get(path))) {
                Some((_, Some(Some(texture)))) => Look::Picture(texture.clone()),
                Some((path, None)) => {
                    wanted.push(path.clone());
                    Look::Wanted
                }
                None | Some((_, Some(None))) => Look::Missing,
            };
            let has = has(&game.product_id);
            Tile {
                id: egui::Id::unique(("store game", &game.product_id)),
                title: game.name.clone(),
                about: about(game, has),
                price: tag(game, has),
                badge: in_game_pass(game, has).then(text::store_game_pass),
                look,
                video: false,
            }
        };
        let chosen = capture_tiles::show(
            ui,
            "store",
            Shape::Square,
            games.len(),
            &mut self.focus,
            tile,
        );
        if let Some(index) = chosen {
            self.panel = Some(Panel {
                game: games[index].clone(),
                focus: true,
            });
        }
    }

    /// Draws the panel of the game chosen, and does what the user asks.
    fn show_panel(&mut self, ui: &egui::Ui, has: &impl Fn(&str) -> Has) -> Option<String> {
        let mut panel = self.panel.take()?;
        let has = has(&panel.game.product_id);
        let mut closed = back_pressed(ui);
        let mut in_library = None;
        let window = ui.ctx().content_rect().size();
        let modal = egui::Modal::new(egui::Id::unique("store panel"))
            .frame(theme::over_video().inner_margin(28))
            .show(ui.ctx(), |ui| {
                ui.set_width(PANEL.min(window.x - 80.0));
                let name = theme::semibold(&panel.game.name, theme::HEADING);
                ui.add(egui::Label::new(name).wrap());
                ui.add_space(4.0);
                show_offer(ui, &panel.game, has);
                ui.add_space(12.0);
                ui.add(egui::Label::new(self.browser_text()).wrap());
                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    let mut first = std::mem::take(&mut panel.focus);
                    let mut button = |ui: &mut egui::Ui, button: egui::Button<'_>| {
                        let button = ui.add(button);
                        if std::mem::take(&mut first) {
                            button.request_focus();
                        }
                        button.clicked()
                    };
                    if has.in_library && button(ui, theme::main_button(text::store_in_library())) {
                        in_library = Some(panel.game.product_id.clone());
                    }
                    let to_buy = !has.owned && matches!(panel.game.price, Price::Costs { .. });
                    let page = match (to_buy, has.in_library) {
                        (true, false) => theme::main_button(text::store_buy()),
                        (true, true) => egui::Button::new(text::store_buy()),
                        (false, _) => egui::Button::new(text::store_see()),
                    };
                    if button(ui, page)
                        && let Some(page) = page_of(&panel.game.product_id)
                    {
                        self.open(ui, &page);
                    }
                    if button(ui, egui::Button::new(text::button_close())) {
                        closed = true;
                    }
                });
            });
        if closed || in_library.is_some() || modal.backdrop_response.clicked() {
            self.focus.panel_closed();
        } else {
            self.panel = Some(panel);
        }
        in_library
    }

    /// Says that the browser opens, and that its account can be another.
    fn browser_text(&self) -> String {
        match &self.account {
            Some(account) => text::store_browser_account(account),
            None => text::store_browser().to_owned(),
        }
    }

    /// Opens `page` in the browser.
    fn open(&mut self, ui: &egui::Ui, page: &str) {
        ui.ctx().open_url(egui::OpenUrl::new_tab(page));
        self.trip = Trip::Opened;
    }
}

/// The price to show of `game`; none for one that the user `has`, or
/// without a price in money.
fn tag(game: &StoreGame, has: Has) -> Option<PriceTag> {
    match &game.price {
        Price::Costs { now, sale } if !has.owned => Some(PriceTag {
            now: now.clone(),
            sale: sale.clone(),
        }),
        _ => None,
    }
}

/// Whether to say that Game Pass has `game`, which one who `has` it need not
/// know.
fn in_game_pass(game: &StoreGame, has: Has) -> bool {
    game.game_pass && !has.owned
}

/// Draws what `game` costs in its panel.
fn show_offer(ui: &mut egui::Ui, game: &StoreGame, has: Has) {
    price_tag::line(ui, |ui| {
        match tag(game, has) {
            Some(tag) => {
                price_tag::show(ui, &tag, theme::HEADING);
                if let Some(less) = tag.sale.as_ref().and_then(price_tag::less) {
                    price_tag::badge_in_line(ui, &less, Badge::Light);
                }
            }
            None => {
                ui.label(theme::quiet(about(game, has)));
            }
        }
        if in_game_pass(game, has) {
            price_tag::badge_in_line(ui, text::store_game_pass(), Badge::Raised);
        }
    });
}

/// What `game` costs, and what the user `has` of it, in words: what is read
/// out, and what shows without a price in money.
fn about(game: &StoreGame, has: Has) -> String {
    if has.owned {
        return text::store_owned().to_owned();
    }
    match &game.price {
        Price::Free => text::store_free().to_owned(),
        Price::Costs { now, sale: None } => now.clone(),
        Price::Costs {
            now,
            sale: Some(sale),
        } => text::store_sale(now, &sale.before),
        Price::NotSold => text::store_not_sold().to_owned(),
        Price::Unknown => text::store_no_price().to_owned(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use egui::{OutputCommand, vec2};

    use super::*;
    use crate::{
        game_art::Picture, game_catalog::Sale, platform_output::is_openable, ui_pad::events_for_key,
    };

    fn country() -> StoreCountry {
        StoreCountry::of_code("GB").unwrap()
    }

    fn game(product_id: &str, name: &str, price: Price, game_pass: bool) -> StoreGame {
        StoreGame {
            product_id: product_id.to_owned(),
            name: name.to_owned(),
            art: Some(format!("/image/{product_id}")),
            price,
            game_pass,
        }
    }

    fn costs(now: &str, sale: Option<(&str, u8)>) -> Price {
        Price::Costs {
            now: now.to_owned(),
            sale: sale.map(|(before, off)| Sale {
                before: before.to_owned(),
                off,
            }),
        }
    }

    fn games() -> Vec<StoreGame> {
        vec![
            game("CINDER", "Cinder Coast", costs("£49.99", None), false),
            game(
                "DRIFT",
                "Drift Kingdom",
                costs("£18.14", Some(("£54.99", 67))),
                true,
            ),
            game("HOLLOW", "Hollow Tide", costs("£9.99", None), false),
            game("SKYHOOK", "Skyhook", Price::Free, false),
            game("VESPER", "Vesper", Price::NotSold, false),
            game(
                "LONG",
                "Quiet Harbour: The Complete Edition",
                Price::Unknown,
                true,
            ),
        ]
    }

    /// The store after a search that found a game of each kind, with art for
    /// the first.
    pub(crate) fn filled(context: &egui::Context) -> StoreView {
        let mut view = StoreView::default();
        view.set_country(country());
        view.account = Some("TidalFox".to_owned());
        view.text = "coast".to_owned();
        view.look("coast".to_owned());
        view.done(context, StoreDone::Found(1, Some(games())));
        let picture = Picture {
            width: 2,
            height: 2,
            rgba: [90, 140, 160, 255].repeat(4),
        };
        view.done(
            context,
            StoreDone::Art("/image/CINDER".to_owned(), Some(picture)),
        );
        view
    }

    impl StoreView {
        /// Opens the panel of the game `index`, for a picture.
        pub(crate) fn open_for_picture(&mut self, index: usize) {
            self.panel = Some(Panel {
                game: games()[index].clone(),
                focus: true,
            });
        }

        pub(crate) fn show_panel_for_picture(&mut self, ui: &egui::Ui) {
            self.show_panel(ui, &|_| Has {
                owned: false,
                in_library: true,
            });
        }

        pub(crate) fn fail_for_picture(&mut self) {
            self.answer = Answer::Failed;
        }
    }

    /// A frame of `view` with `events`. Gives the pages it opens and the game
    /// to show in the library. The user owns HOLLOW and has DRIFT in the
    /// cloud.
    fn frame(
        context: &egui::Context,
        view: &mut StoreView,
        events: Vec<egui::Event>,
    ) -> (Vec<String>, Option<String>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(1280.0, 720.0),
            )),
            events,
            ..egui::RawInput::default()
        };
        let mut chosen = None;
        let mut output = context.run_ui(input, |ui| {
            let has = |id: &str| Has {
                owned: id == "HOLLOW",
                in_library: id == "HOLLOW" || id == "DRIFT",
            };
            chosen = view.show(ui, has).or(chosen.take());
        });
        output.textures_delta.clear();
        let commands = output.platform_output.commands.into_iter();
        let pages = commands.filter_map(|command| match command {
            OutputCommand::OpenUrl(open) => Some(open.url),
            _ => None,
        });
        (pages.collect(), chosen)
    }

    /// Opens the panel of the game `index` and presses its button `number`.
    fn press(index: usize, number: usize) -> (StoreView, Vec<String>, Option<String>) {
        let context = theme::new_context();
        let mut view = filled(&context);
        frame(&context, &mut view, Vec::new());
        view.open_for_picture(index);
        for _ in 0..3 {
            let (pages, chosen) = frame(&context, &mut view, Vec::new());
            assert!(pages.is_empty() && chosen.is_none(), "nothing by itself");
        }
        for _ in 0..number {
            frame(&context, &mut view, events_for_key(egui::Key::Tab));
        }
        let (pages, chosen) = frame(&context, &mut view, events_for_key(egui::Key::Enter));
        (view, pages, chosen)
    }

    #[test]
    fn the_address_has_a_checked_product_id_and_nothing_else() {
        let page = page_of("9N6J4RNFPKKL").unwrap();
        assert_eq!(page, "https://www.xbox.com/games/store/x/9N6J4RNFPKKL");
        assert!(is_openable(&page) && is_openable(ALL_GAMES));
        for bad in ["", "../x", "9N6J?a=b", "9N6J#x", "9N 6J", "9N6J/.."] {
            assert_eq!(page_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_search_is_asked_for_once_and_not_without_a_text() {
        let context = theme::new_context();
        let mut view = StoreView::default();
        view.set_country(country());
        view.look(String::new());
        assert_eq!(view.take_wanted(), StoreWanted::default());

        frame(&context, &mut view, events_for_key(SEARCH_KEY));
        frame(
            &context,
            &mut view,
            vec![egui::Event::Text(" vesper ".to_owned())],
        );
        assert_eq!(view.take_wanted().search, None, "not while the user types");
        frame(&context, &mut view, events_for_key(egui::Key::Enter));

        let wanted = view.take_wanted().search;
        assert_eq!(wanted, Some((1, "vesper".to_owned(), country())));
        frame(&context, &mut view, Vec::new());
        assert_eq!(view.take_wanted().search, None);
    }

    #[test]
    fn only_the_answer_to_the_last_search_shows() {
        let context = theme::new_context();
        let mut view = StoreView::default();
        view.set_country(country());
        view.look("one".to_owned());
        view.look("two".to_owned());

        view.done(&context, StoreDone::Found(1, Some(games())));
        assert!(matches!(view.answer, Answer::Asking));
        view.done(&context, StoreDone::Found(2, None));
        assert!(matches!(view.answer, Answer::Failed));

        view.look("three".to_owned());
        view.signed_out();
        view.done(&context, StoreDone::Found(1, Some(games())));
        assert!(matches!(view.answer, Answer::None) && view.text.is_empty());
    }

    #[test]
    fn another_country_asks_again_and_the_same_does_not() {
        let context = theme::new_context();
        let mut view = filled(&context);
        view.take_wanted();
        view.set_country(country());
        assert_eq!(view.take_wanted(), StoreWanted::default());

        let poland = StoreCountry::of_code("PL").unwrap();
        view.set_country(poland);
        let wanted = view.take_wanted().search;
        assert_eq!(wanted, Some((2, "coast".to_owned(), poland)));
    }

    #[test]
    fn a_game_says_what_it_costs_or_that_the_user_has_it() {
        let texts: Vec<String> = games()
            .iter()
            .map(|game| about(game, Has::default()))
            .collect();
        assert_eq!(
            texts,
            [
                "£49.99",
                "£18.14, was £54.99",
                "£9.99",
                "Free",
                "Not sold",
                "Price not known",
            ]
        );
        let owned = Has {
            owned: true,
            in_library: true,
        };
        assert_eq!(about(&games()[2], owned), "You have it");
    }

    #[test]
    fn a_game_that_the_user_has_shows_no_price_and_no_game_pass() {
        let game = &games()[1];
        let shown = tag(game, Has::default()).unwrap();
        assert_eq!(price_tag::less(&shown.sale.unwrap()).unwrap(), "-67%");
        assert!(in_game_pass(game, Has::default()));
        let owned = Has {
            owned: true,
            in_library: true,
        };
        assert!(tag(game, owned).is_none() && !in_game_pass(game, owned));
        assert!(tag(&games()[3], Has::default()).is_none(), "free");
    }

    #[test]
    fn a_game_to_buy_opens_its_page_and_the_owned_games_are_asked_for_on_the_way_back() {
        let (mut view, pages, chosen) = press(0, 0);
        assert_eq!(pages, ["https://www.xbox.com/games/store/x/CINDER"]);
        assert_eq!(chosen, None);

        assert!(!view.came_back(true), "it has not left yet");
        assert!(!view.came_back(false));
        assert!(!view.came_back(false));
        assert!(view.came_back(true));
        assert!(!view.came_back(false) && !view.came_back(true), "once");
    }

    #[test]
    fn a_game_that_the_library_has_is_shown_there_first() {
        let (view, pages, chosen) = press(2, 0);
        assert!(pages.is_empty());
        assert_eq!(chosen.as_deref(), Some("HOLLOW"));
        assert!(view.panel.is_none());
        // Its page is still one press away.
        let (_, pages, _) = press(2, 1);
        assert_eq!(pages, ["https://www.xbox.com/games/store/x/HOLLOW"]);
    }

    #[test]
    fn closing_the_panel_opens_nothing() {
        let (mut view, pages, chosen) = press(3, 1);
        assert!(pages.is_empty() && chosen.is_none());
        assert!(view.panel.is_none());
        assert!(!view.came_back(false) && !view.came_back(true));
    }
}
