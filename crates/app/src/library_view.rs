//! The "My library" tab of the main window (#212,
//! [record](../../../docs/decisions/library.md)): a console's games as a
//! grid of tiles, with their art, from the list kept on disk at once and
//! then from Xbox Live, and after them the games that the account may play
//! in the cloud (#237), and those that it owns and has not installed (#252).
//! Choosing a tile opens the page of its game, which
//! starts it (#249).

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    time::Instant,
};

use crate::{
    captures_view::CapturesView,
    cloud_art::{CloudArtStore, WantedArt},
    cloud_icon,
    cloud_library::CloudGame,
    config::CloudGames,
    console_command::CommandError,
    console_drives::Drive,
    console_install::{Download, InstallState, Installs},
    console_library::Game,
    console_power::{PowerChange, STANDBY},
    console_uninstall::{UninstallError, UninstallState},
    console_view::TURN_OFF_KEY,
    favourite_icon,
    filter_panel::{FilterPanel, Offered},
    friends_view::FriendsView,
    game_art,
    game_details::{GameDetails, Genre},
    game_page::{GameNow, GamePage, PageAnswer, PageGame, PageShortcut, ShortcutChange},
    game_progress::GameProgress,
    game_shortcut::{GameShortcuts, StartsOn},
    install_icon,
    library_filter::{Filter, Order, SortedBy},
    library_marks::{Marked, Marks},
    library_store::LibraryStore,
    main_frame, over_video,
    owned_library::OwnedGame,
    phone,
    play_history::{self, PlayHistory},
    remote_pictures::RemotePictures,
    row_list::rows_to_draw,
    screens::{Action, ConsoleEntry},
    settings_screen::back_pressed,
    size_text::free_text,
    store_view::{Has, StoreView},
    text, theme,
    xbox_api::ApiError,
};

/// The key that the controller's Y is given to egui as: one that keyboards
/// do not have, as a letter would also be typed in the search.
pub(crate) const SEARCH_KEY: egui::Key = egui::Key::F24;

/// The key that opens the filter: X, on the controller too, where the other
/// tab turns a console off with it.
const FILTER_KEY: egui::Key = TURN_OFF_KEY;

/// The width of the search field, in points.
const SEARCH: f32 = 320.0;
/// The room for what stands beside it.
const BESIDE_SEARCH: f32 = 500.0;
/// The room that the text before the list of consoles needs.
const GAMES_ON: f32 = 110.0;
/// The width of the list of the games' orders, in points.
const ORDER: f32 = 180.0;
/// The most pictures read and decoded in one frame, so that scrolling past
/// many stays smooth.
const DECODES_A_FRAME: usize = 2;
/// How many pictures are held in the graphics memory before those far from
/// the screen are let go: each takes about 0.4 MB.
const HELD_PICTURES: usize = 150;

/// The least width and height of a tile's picture, in points: a row's tiles
/// grow to fill it.
const TILE: f32 = 160.0;
/// The space between tiles.
const TILE_GAP: f32 = 20.0;
/// The height of the game's name beneath its picture.
const TILE_NAME: f32 = 32.0;
/// The height of a group's heading (#246).
const GROUP_HEADING: f32 = 44.0;
/// The space left at the right for the scroll bar.
const SCROLL_BAR: f32 = 14.0;

/// What came of a frame of the library over the video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Overlay {
    /// Still open.
    Open,
    /// Closed with "Close", Escape or B.
    Closed,
    /// Closed by choosing the game of this product ID.
    Chosen(String),
}

/// A game of the grid.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Tile {
    /// Its product ID on the console when it is installed, else in the
    /// cloud.
    product_id: String,
    name: String,
    installed: bool,
    /// Whether the account owns it and it is not installed (#252).
    to_install: bool,
    /// The game in the cloud, when the account may play it there.
    cloud: Option<CloudGame>,
    /// The path of its art on the image server, when it is not installed.
    art: Option<String>,
    /// Its size on the console, in bytes, when it is known.
    size: Option<u64>,
    /// When it was last played, as far as the console's list says.
    last_played: Option<String>,
    /// How many minutes it was played, when the order asks for it.
    minutes: Option<u64>,
}

/// Whether a tile is an installed game's, and its product ID: a split
/// library has two tiles for a game that is on both, and the art of each
/// comes from its own place.
type ArtKey = (bool, String);

impl Tile {
    fn art_key(&self) -> ArtKey {
        (self.installed, self.product_id.clone())
    }
}

/// The focus stays on a game's own tile while rows come and go.
fn tile_id(tile: &Tile) -> egui::Id {
    egui::Id::unique(("library tile", tile.installed, &tile.product_id))
}

/// Games of the grid that stand together.
struct Group {
    /// The text above them; none when the grid is one list.
    heading: Option<&'static str>,
    tiles: Vec<Tile>,
}

impl Group {
    /// The height above its first row.
    fn above(&self) -> f32 {
        self.heading.map_or(0.0, |_| GROUP_HEADING)
    }
}

fn search_id() -> egui::Id {
    egui::Id::unique("library search")
}

/// The tabs of the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Tab {
    #[default]
    Consoles,
    Library,
    /// The user's friends (#250).
    Friends,
    /// What the client saved (#261).
    Captures,
    /// The settings, which are a screen of their own (#221).
    Settings,
}

/// What "My library" shows (#292).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Place {
    #[default]
    Games,
    Store,
}

/// What the tabs beside the consoles and the settings show, kept across sessions.
#[derive(Default)]
pub(crate) struct LibraryView {
    /// The tab shown.
    pub(crate) tab: Tab,
    /// Whether the user's games or the store show in "My library".
    pub(crate) place: Place,
    /// The store (#292).
    pub(crate) store_view: StoreView,
    /// The server ID of the console whose games show.
    pub(crate) console: Option<String>,
    /// Its games, last played first.
    pub(crate) games: Vec<Game>,
    /// Its drives, the default one first, when they are known (#255).
    drives: Vec<Drive>,
    /// Whether Xbox Live is being asked.
    pub(crate) updating: bool,
    /// Why the last update failed.
    pub(crate) line: Option<&'static str>,
    /// The games that the account may play in the cloud, last played there
    /// first and then by name (#237).
    pub(crate) cloud: Vec<CloudGame>,
    /// Whether Xbox Cloud Gaming is being asked for them.
    pub(crate) cloud_updating: bool,
    /// Why they could not be had the last time.
    pub(crate) cloud_line: Option<&'static str>,
    /// The console games that the account owns, by name (#252).
    owned: Vec<OwnedGame>,
    /// Whether they are to be asked for, and whether they are being so.
    owned_wanted: bool,
    owned_updating: bool,
    /// Whether they could not be had the last time.
    owned_failed: bool,
    /// The installs on the console shown.
    pub(crate) installs: Installs,
    /// The uninstalls there that go on or failed, by product ID in capitals
    /// (#253).
    uninstalls: HashMap<String, UninstallState>,
    /// Whether the console's games are to be listed again.
    relist: bool,
    /// How the cloud's games show; none are held while they are hidden
    /// (#246).
    cloud_games: CloudGames,
    /// The text that the games shown have in their name.
    pub(crate) search: String,
    /// Which games show, and in what order (#247).
    pub(crate) filter: Filter,
    order: Order,
    /// The user's favourite and hidden games (#256).
    marks: Marks,
    /// When and for how long its games were played, for the order (#259).
    history: PlayHistory,
    /// Makes shortcuts of games, where the system takes them (#257).
    pub(crate) shortcuts: Option<GameShortcuts>,
    /// The panel that sets the filter, while it shows.
    filter_panel: Option<FilterPanel>,
    /// What the filter knows of each game, by product ID in capitals.
    pub(crate) details: HashMap<String, GameDetails>,
    /// Whether the search had the keyboard in the last frame.
    searching: bool,
    /// The tile that the grid last scrolled to, as it took the focus.
    scrolled_to: Option<egui::Id>,
    /// Whether the first tile is to take the keyboard from the search.
    to_first: bool,
    /// The page of a game in place of the grid, with the game's tile, while
    /// it shows (#249).
    page: Option<(Tile, GamePage)>,
    /// The tile to give the focus back to, once the page has closed.
    back_to: Option<egui::Id>,
    /// The friends tab.
    pub(crate) friends: FriendsView,
    /// The captures tab.
    pub(crate) captures: CapturesView,
    /// The pictures of the page and of the friends.
    pub(crate) pictures: RemotePictures,
    store: Option<LibraryStore>,
    cloud_art: Option<CloudArtStore>,
    /// The art that the tiles drawn last lack.
    wanted: Vec<WantedArt>,
    /// How many pictures the frame being drawn has decoded.
    decoded: usize,
    /// The art of each tile, once read; none for one without art.
    art: HashMap<ArtKey, Option<egui::TextureHandle>>,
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
    /// A view whose art and kept games come from `store`, and whose cloud
    /// games' art comes from `cloud_art`.
    pub(crate) fn new(store: Option<LibraryStore>, cloud_art: Option<CloudArtStore>) -> Self {
        Self {
            marks: store.as_ref().map(LibraryStore::marks).unwrap_or_default(),
            store,
            cloud_art,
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
            self.drives.clear();
            self.uninstalls.clear();
        }
        self.console = Some(server_id.to_owned());
        if let Some(store) = &self.store {
            self.games = store.games(server_id);
        }
        self.load_details();
        self.updating = true;
        self.line = None;
        self.page = None;
        self.owned_wanted = true;
        self.history.opened();
        self.installs.open(server_id, Instant::now());
    }

    /// Takes what Xbox Live gave for the console `server_id`. Gives the
    /// games whose art is to be fetched; none when the answer is for
    /// another console or failed.
    pub(crate) fn listed(
        &mut self,
        server_id: &str,
        result: Result<Vec<Game>, CommandError>,
    ) -> Option<Vec<Game>> {
        if self.console.as_deref() != Some(server_id) {
            return None;
        }
        self.updating = false;
        match result {
            Ok(games) => {
                self.games = games.clone();
                self.installs.listed(&self.installed_ids());
                self.show_installed();
                Some(games)
            }
            Err(error) => {
                self.line = Some(error.library_line());
                None
            }
        }
    }

    /// Takes the drives of the console `server_id`. Those of before stay
    /// when there are none, as they could not be had.
    pub(crate) fn drives_listed(&mut self, server_id: &str, drives: Vec<Drive>) {
        if self.console.as_deref() == Some(server_id) && !drives.is_empty() {
            self.drives = drives;
        }
    }

    /// The free space of each drive, named when there are several (#255).
    fn drive_lines(&self) -> Vec<String> {
        let several = self.drives.len() > 1;
        let line = |drive: &Drive| {
            let (free, total) = (free_text(drive.free), free_text(drive.total));
            if several && !drive.name.is_empty() {
                text::library_free_on(&drive.name, free, total)
            } else {
                text::library_free(free, total)
            }
        };
        self.drives.iter().map(line).collect()
    }

    /// What the order needs to know of when games were played, for the caller
    /// to ask (#259).
    pub(crate) fn take_wanted_history(&mut self) -> Option<play_history::Wanted> {
        let minutes = match self.order {
            Order::LastPlayed => false,
            Order::MostPlayed => true,
            _ => return None,
        };
        let titles: Vec<u32> = if minutes {
            let console = self.games.iter().map(|game| &game.product_id);
            let owned = self.owned.iter().map(|game| &game.product_id);
            let cloud = self.cloud.iter().map(|game| &game.product_id);
            let all = console.chain(owned).chain(cloud);
            let on_console = self.console_titles();
            all.filter_map(|id| self.title_of(&on_console, id))
                .collect()
        } else {
            Vec::new()
        };
        self.history.take_wanted(titles.into_iter(), minutes)
    }

    pub(crate) fn history_answered(&mut self, result: Result<play_history::Answer, ApiError>) {
        self.history.answered(result);
    }

    /// The request for it was given up, as the library was left.
    pub(crate) fn history_given_up(&mut self) {
        self.history.given_up();
    }

    /// The title IDs of the console's games, by product ID in capitals.
    fn console_titles(&self) -> HashMap<String, u32> {
        self.games
            .iter()
            .filter(|game| game.title_id != 0)
            .map(|game| (game.product_id.to_ascii_uppercase(), game.title_id))
            .collect()
    }

    /// The title ID of the game `product_id`, when it is known: that of
    /// `on_console`, [`LibraryView::console_titles`], first.
    fn title_of(&self, on_console: &HashMap<String, u32>, product_id: &str) -> Option<u32> {
        let id = product_id.to_ascii_uppercase();
        let known = || self.details.get(&id)?.title_id;
        on_console.get(&id).copied().or_else(known)
    }

    /// The product IDs of the console's games, in capitals.
    fn installed_ids(&self) -> HashSet<String> {
        self.games
            .iter()
            .map(|game| game.product_id.to_ascii_uppercase())
            .collect()
    }

    /// Lets the page of a game that is on the console now start it there.
    fn show_installed(&mut self) {
        if let Some((tile, page)) = &mut self.page
            && tile.to_install
            && let Some(game) = self
                .games
                .iter()
                .find(|game| game.product_id.eq_ignore_ascii_case(&tile.product_id))
        {
            tile.installed = true;
            tile.to_install = false;
            tile.product_id = game.product_id.clone();
            page.game.to_install = false;
            page.game.installed = Some(game.product_id.clone());
            page.game.size = game.size;
        }
    }

    /// Takes what came of the uninstall of the game `product_id` from the
    /// console `server_id`. Its page then has what the game offers without
    /// the console, and closes when that is nothing.
    pub(crate) fn uninstalled(
        &mut self,
        server_id: &str,
        product_id: &str,
        result: Result<(), UninstallError>,
        now: Instant,
    ) {
        if self.console.as_deref() != Some(server_id) {
            return;
        }
        let id = product_id.to_ascii_uppercase();
        // Whatever came of it, the console's own list is right.
        self.relist = true;
        if let Err(error) = result {
            self.uninstalls.insert(id, UninstallState::Failed(error));
            return;
        }
        self.uninstalls.remove(&id);
        self.games
            .retain(|game| !game.product_id.eq_ignore_ascii_case(product_id));
        // The downloads still tell of its install: a new one has to be told
        // from it.
        self.installs.open(server_id, now);
        let Some((mut tile, mut page)) = self
            .page
            .take_if(|(tile, _)| tile.product_id.eq_ignore_ascii_case(product_id))
        else {
            return;
        };
        let owned = self.owned.iter().find(|game| game.product_id == id);
        if owned.is_none() && tile.cloud.is_none() {
            return;
        }
        let in_cloud = tile.cloud.as_ref().and_then(|game| game.art.clone());
        tile.art = owned.and_then(|game| game.art.clone()).or(in_cloud);
        tile.installed = false;
        tile.to_install = owned.is_some();
        page.game.installed = None;
        page.game.size = None;
        page.game.to_install = tile.to_install;
        self.page = Some((tile, page));
    }

    /// The uninstalls were given up, as a session starts: the console's list
    /// tells what became of them.
    pub(crate) fn uninstalls_given_up(&mut self) {
        self.uninstalls.clear();
    }

    /// Whether the console's games are to be listed again, once.
    pub(crate) fn take_relist(&mut self) -> bool {
        // Both, so that one listing serves both.
        let installed = self.installs.take_relist();
        std::mem::take(&mut self.relist) || installed
    }

    /// Whether there are owned games.
    pub(crate) fn has_owned(&self) -> bool {
        !self.owned.is_empty()
    }

    /// Whether the owned games are to be asked for, once each time the
    /// library opens (#252).
    pub(crate) fn take_owned_wanted(&mut self) -> bool {
        std::mem::take(&mut self.owned_wanted)
    }

    /// Shows `kept`, the owned games of the last time, while they are asked
    /// for.
    pub(crate) fn open_owned(&mut self, kept: Vec<OwnedGame>) {
        self.owned = kept;
        self.owned_updating = true;
        self.owned_failed = false;
    }

    /// Takes the owned games. Those of before stay after a failure.
    pub(crate) fn owned_listed(&mut self, result: Result<Vec<OwnedGame>, ApiError>) {
        self.owned_updating = false;
        self.owned_failed = result.is_err();
        if let Ok(games) = result {
            self.owned = games;
            self.load_details();
        }
    }

    /// The request for the owned games was given up; they are asked for when
    /// the library opens again.
    pub(crate) fn owned_given_up(&mut self) {
        self.owned_updating = false;
    }

    /// The console whose downloads are to be asked for at `now`, while the
    /// library shows; none without owned games, as only those can be
    /// installed from here.
    pub(crate) fn take_installs_due(&mut self, now: Instant) -> Option<String> {
        if self.owned.is_empty() {
            return None;
        }
        self.installs.take_due(now)
    }

    /// The names of the games whose installs from here ended, and whether
    /// each is on the console (#258).
    pub(crate) fn take_install_ends(&mut self) -> Vec<(String, bool)> {
        let ended = self.installs.take_ended();
        let named = ended.into_iter().filter_map(|(id, installed)| {
            let owned = self.owned.iter().find(|game| game.product_id == id);
            let listed = || {
                let mut games = self.games.iter();
                games.find(|game| game.product_id.eq_ignore_ascii_case(&id))
            };
            let name = owned.map(|game| &game.name);
            let name = name.or_else(|| listed().map(|game| &game.name))?;
            Some((name.clone(), installed))
        });
        named.collect()
    }

    /// Takes the downloads of the console `server_id` at `now`.
    pub(crate) fn installs_answered(
        &mut self,
        server_id: &str,
        result: Result<Vec<Download>, CommandError>,
        now: Instant,
    ) {
        let installed = self.installed_ids();
        self.installs.answered(server_id, result, &installed, now);
    }

    /// Reads the games' details again, for the filter.
    fn load_details(&mut self) {
        if let Some(store) = &self.store {
            self.details = store.details().load();
        }
    }

    /// Takes the order that the user chose before.
    pub(crate) fn restore_order(&mut self) {
        if let Some(store) = &self.store {
            self.order = store.order();
        }
    }

    /// Shows the cloud's games as `cloud_games` says (#246). True when they
    /// were hidden and are not any more, so that they have to be asked for.
    pub(crate) fn show_cloud_games(&mut self, cloud_games: CloudGames) -> bool {
        let hidden = !self.has_cloud();
        self.cloud_games = cloud_games;
        if !self.has_cloud() {
            self.cloud.clear();
            self.cloud_updating = false;
            self.cloud_line = None;
            self.page = None;
            // The panel no longer offers these.
            self.filter.cloud = None;
            if self.owned.is_empty() {
                self.filter.installed = None;
            }
        }
        hidden && self.has_cloud()
    }

    /// Whether the cloud's games show, and so are asked for.
    pub(crate) fn has_cloud(&self) -> bool {
        self.cloud_games != CloudGames::Hide
    }

    /// Shows `kept`, the cloud's games of the last time, while Xbox Cloud
    /// Gaming is asked for them (#237).
    pub(crate) fn open_cloud(&mut self, kept: Vec<CloudGame>) {
        self.cloud = kept;
        self.cloud_updating = true;
        self.cloud_line = None;
    }

    /// Takes what Xbox Cloud Gaming gave: the games, or the line that says
    /// why there are none, if any.
    pub(crate) fn cloud_listed(&mut self, result: Result<Vec<CloudGame>, Option<&'static str>>) {
        self.cloud_updating = false;
        match result {
            Ok(games) => {
                self.cloud = games;
                self.load_details();
            }
            Err(line) => self.cloud_line = line,
        }
    }

    /// Whether the page of a game shows in place of the grid.
    pub(crate) fn page_open(&self) -> bool {
        self.page.is_some()
    }

    /// Shows `page` for the first game that is to be installed as it says.
    #[cfg(test)]
    pub(crate) fn open_page(&mut self, page: GamePage) {
        let mut tiles = self.tiles().into_iter();
        let tile = tiles.find(|tile| tile.to_install == page.game.to_install);
        self.page = tile.map(|tile| (tile, page));
    }

    /// The title ID of the game whose progress the page waits for, once,
    /// for the caller to ask.
    pub(crate) fn take_wanted_progress(&mut self) -> Option<u32> {
        self.page.as_mut()?.1.take_wanted()
    }

    /// Takes the progress in the game `title_id`.
    pub(crate) fn progress_answered(
        &mut self,
        title_id: u32,
        result: Result<GameProgress, ApiError>,
    ) {
        if let Some((_, page)) = &mut self.page {
            page.answered(title_id, result);
        }
    }

    /// The art that the tiles drawn last lack, for the caller to fetch.
    pub(crate) fn take_wanted(&mut self) -> Vec<WantedArt> {
        std::mem::take(&mut self.wanted)
    }

    /// Reads the art and the details again, as new ones were kept.
    pub(crate) fn art_updated(&mut self) {
        self.art.clear();
        self.load_details();
    }

    /// Reads the art of the cloud game `product_id` again, as it was
    /// fetched.
    pub(crate) fn cloud_art_fetched(&mut self, product_id: &str) {
        self.art.remove(&(false, product_id.to_owned()));
    }

    /// Forgets the games, the art and the marks, as the user signed out.
    pub(crate) fn signed_out(&mut self) {
        self.cleared();
        self.captures.signed_out();
        self.store_view.signed_out();
        self.place = Place::Games;
        self.marks = Marks::default();
    }

    /// Forgets the games and the art, as the library was cleared.
    pub(crate) fn cleared(&mut self) {
        self.games.clear();
        self.drives.clear();
        self.cloud.clear();
        self.owned.clear();
        self.installs = Installs::default();
        self.uninstalls.clear();
        self.relist = false;
        self.art.clear();
        self.details.clear();
        self.history = PlayHistory::default();
        self.page = None;
        self.pictures.clear();
    }

    /// The games of the grid: the console's in their order, then those that
    /// the account owns by name, and then the cloud's, each without those
    /// before it, or all in the order chosen, and the favourites before the
    /// others; those that match the filter and whose name has the text
    /// searched for, ignoring case.
    fn tiles(&self) -> Vec<Tile> {
        let mut cloud: HashMap<String, &CloudGame> = self
            .cloud
            .iter()
            .map(|game| (game.product_id.to_ascii_uppercase(), game))
            .collect();
        // Each group has every game of its place, so one on both is in both.
        let split = self.cloud_games == CloudGames::Split;
        let search = self.search.trim().to_lowercase();
        let found = |name: &str| search.is_empty() || name.to_lowercase().contains(&search);
        let matches = |id: &str, installed, cloud| {
            self.marks.of(id).hidden == self.filter.hidden
                && self.filter.matches(installed, cloud, self.details.get(id))
        };
        let mut tiles: Vec<Tile> = Vec::with_capacity(self.games.len() + self.cloud.len());
        for game in &self.games {
            let id = game.product_id.to_ascii_uppercase();
            let in_cloud = cloud.remove(&id);
            if found(&game.name) && matches(&id, true, in_cloud.is_some()) {
                tiles.push(Tile {
                    product_id: game.product_id.clone(),
                    name: game.name.clone(),
                    installed: true,
                    to_install: false,
                    cloud: in_cloud.filter(|_| !split).cloned(),
                    art: None,
                    size: game.size,
                    last_played: game.last_played.clone(),
                    minutes: None,
                });
            }
        }
        let installed = self.installed_ids();
        for game in &self.owned {
            if installed.contains(&game.product_id) {
                continue;
            }
            // In a split library the cloud's group has it too.
            let in_cloud = if split {
                cloud.get(&game.product_id).copied()
            } else {
                cloud.remove(&game.product_id)
            };
            if found(&game.name) && matches(&game.product_id, false, in_cloud.is_some()) {
                tiles.push(Tile {
                    product_id: game.product_id.clone(),
                    name: game.name.clone(),
                    installed: false,
                    to_install: true,
                    cloud: in_cloud.filter(|_| !split).cloned(),
                    art: game.art.clone(),
                    size: None,
                    last_played: None,
                    minutes: None,
                });
            }
        }
        tiles.extend(
            self.cloud
                .iter()
                .filter(|game| {
                    let id = game.product_id.to_ascii_uppercase();
                    (split || cloud.contains_key(&id))
                        && found(&game.name)
                        && matches(&id, installed.contains(&id), true)
                })
                .map(|game| Tile {
                    product_id: game.product_id.clone(),
                    name: game.name.clone(),
                    installed: false,
                    to_install: false,
                    cloud: Some(game.clone()),
                    art: game.art.clone(),
                    size: None,
                    last_played: None,
                    minutes: None,
                }),
        );
        if matches!(self.order, Order::LastPlayed | Order::MostPlayed) {
            let on_console = self.console_titles();
            for tile in &mut tiles {
                let Some(title) = self.title_of(&on_console, &tile.product_id) else {
                    continue;
                };
                if let Some(time) = self.history.time(title) {
                    tile.last_played = Some(time.to_owned());
                }
                tile.minutes = self.history.minutes(title);
            }
        }
        self.order.sort(&mut tiles, |tile| SortedBy {
            name: &tile.name,
            size: tile.size,
            last_played: tile.last_played.as_deref(),
            minutes: tile.minutes,
        });
        // Stable, so each part keeps the order.
        tiles.sort_by_cached_key(|tile| !self.marks.of(&tile.product_id).favourite);
        tiles
    }

    /// The genres of the library's games, whatever the filter.
    fn genres(&self) -> BTreeSet<Genre> {
        let installed = self.games.iter().map(|game| &game.product_id);
        installed
            .chain(self.owned.iter().map(|game| &game.product_id))
            .chain(self.cloud.iter().map(|game| &game.product_id))
            .filter_map(|id| self.details.get(&id.to_ascii_uppercase()))
            .flat_map(|details| details.genres.iter().copied())
            .collect()
    }

    /// The games of the grid in their groups: one without a heading, or the
    /// installed games, those to install and the cloud's, each when it has
    /// any (#246).
    fn groups(&self) -> Vec<Group> {
        let tiles = self.tiles();
        if self.cloud_games != CloudGames::Split {
            return vec![Group {
                heading: None,
                tiles,
            }];
        }
        let (installed, others): (Vec<Tile>, Vec<Tile>) =
            tiles.into_iter().partition(|tile| tile.installed);
        let (to_install, cloud) = others.into_iter().partition(|tile| tile.to_install);
        [
            (text::library_installed(), installed),
            (text::filter_not_installed(), to_install),
            (text::library_in_cloud(), cloud),
        ]
        .into_iter()
        .filter(|(_, tiles): &(_, Vec<Tile>)| !tiles.is_empty())
        .map(|(heading, tiles)| Group {
            heading: Some(heading),
            tiles,
        })
        .collect()
    }

    /// What the console's games wait for or why there are none; none when
    /// there is nothing to say.
    pub(crate) fn state_line(&self) -> Option<&'static str> {
        if self.updating {
            Some(text::library_updating())
        } else {
            self.line
                .or(self.games.is_empty().then_some(text::library_no_games()))
        }
    }

    /// [`LibraryView::state_line`] for the tab, which has the cloud's games
    /// too. `without_console` says why there is no console.
    fn tab_line(&self, without_console: Option<&'static str>) -> Option<&'static str> {
        if self.updating || self.cloud_updating || self.owned_updating || self.history.asking {
            return Some(text::library_updating());
        }
        let owned_line = self.owned_failed.then(text::library_owned_not_listed);
        let ordered = matches!(self.order, Order::LastPlayed | Order::MostPlayed);
        let history_line = (ordered && self.history.failed).then(text::library_no_history);
        let line = self.line.or(self.cloud_line).or(owned_line);
        line.or(history_line).or_else(|| {
            let empty = self.games.is_empty() && self.cloud.is_empty() && self.owned.is_empty();
            empty.then(|| without_console.unwrap_or(text::library_no_games()))
        })
    }

    /// Draws the tab for the consoles `entries`; without any,
    /// `without_console` says why. Gives what the user did.
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        entries: &[ConsoleEntry],
        without_console: Option<&'static str>,
    ) -> Option<Action> {
        let mut action = None;
        // No game of a console that is not there can be started.
        let console = self
            .console
            .as_deref()
            .and_then(|id| entries.iter().find(|entry| entry.server_id == id));
        if console.is_none() {
            self.games.clear();
            self.drives.clear();
            // Nor can one be installed on it.
            self.owned.clear();
        }
        if self.page.is_some() {
            return self.show_page(ui, console);
        }
        ui.horizontal(|ui| {
            ui.heading(text::tab_library());
            // Google Play's rules speak against a way to buy elsewhere.
            if !phone::IS_PHONE {
                ui.add_space(12.0);
                self.places(ui);
            }
            if self.place == Place::Games && entries.len() > 1 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    action = self.console_list(ui, entries);
                    // The places take its room in a narrow window.
                    if ui.available_width() > GAMES_ON {
                        ui.label(theme::quiet(text::library_games_on()));
                    }
                });
            }
        });
        if self.place == Place::Store {
            ui.add_space(10.0);
            self.show_store(ui);
            return None;
        }
        if let Some(line) = self.tab_line(without_console) {
            ui.add_space(4.0);
            ui.add(egui::Label::new(theme::quiet(line)).wrap());
        }
        ui.add_space(10.0);
        let mut pick = false;
        ui.horizontal(|ui| {
            self.search_field(ui);
            self.order_list(ui);
            self.filter_button(ui);
            // The panel covers it.
            pick = ui.button(text::library_pick()).clicked() && self.filter_panel.is_none();
        });
        if !self.drives.is_empty() {
            ui.add_space(6.0);
            theme::facts(ui, self.drive_lines());
        }
        ui.add_space(14.0);
        let chosen = self.grid(ui);
        let cloud = self.has_cloud();
        let genres = match self.filter_panel {
            Some(_) => self.genres(),
            None => BTreeSet::new(),
        };
        if let Some(panel) = &mut self.filter_panel {
            let offered = Offered {
                genres: &genres,
                cloud,
                others: cloud || !self.owned.is_empty(),
                hidden: self.marks.any_hidden(),
            };
            if panel.show(ui, &mut self.filter, offered) {
                self.filter_panel = None;
            }
            return None;
        }
        if pick && self.pick(None, random()) {
            ui.ctx().request_repaint();
            return None;
        }
        if let Some(tile) = chosen {
            self.open_tile(tile, false);
            ui.ctx().request_repaint();
            return None;
        }
        action
    }

    /// The two places, of which one is open.
    fn places(&mut self, ui: &mut egui::Ui) {
        for (place, name) in [
            (Place::Games, text::library_my_games()),
            (Place::Store, text::library_store()),
        ] {
            let button = main_frame::tab(ui, name, theme::BODY, place == self.place);
            if button.clicked() && place != self.place {
                self.place = place;
                self.filter_panel = None;
                self.searching = false;
                ui.ctx().request_repaint();
            }
        }
    }

    /// Draws the store. A game that the library has opens its page there,
    /// from which "Back" comes back to the store.
    fn show_store(&mut self, ui: &mut egui::Ui) {
        let mut store = std::mem::take(&mut self.store_view);
        let chosen = store.show(ui, |product_id| {
            let tile = self.tile_of_product(product_id);
            Has {
                owned: tile
                    .as_ref()
                    .is_some_and(|tile| tile.installed || tile.to_install),
                in_library: tile.is_some(),
            }
        });
        self.store_view = store;
        if let Some(tile) = chosen.and_then(|id| self.tile_of_product(&id)) {
            self.open_tile(tile, false);
            ui.ctx().request_repaint();
        }
    }

    /// Asks for the owned games again, as one may have been bought (#293).
    pub(crate) fn ask_owned_again(&mut self) {
        self.owned_wanted = true;
    }

    /// Opens the page of one of the games that the grid has and that can be
    /// played now, by the number `random`: another than `last` when there is
    /// one (#259). False when there is none.
    fn pick(&mut self, last: Option<&ArtKey>, random: usize) -> bool {
        let mut tiles = self.tiles();
        tiles.retain(|tile| tile.installed || tile.cloud.is_some());
        if tiles.len() > 1 {
            tiles.retain(|tile| Some(&tile.art_key()) != last);
        }
        if tiles.is_empty() {
            return false;
        }
        let tile = tiles.swap_remove(random % tiles.len());
        self.open_tile(tile, true);
        true
    }

    /// Opens the page of the game of `tile`; `picked` is whether the client
    /// chose it.
    fn open_tile(&mut self, tile: Tile, picked: bool) {
        let id = tile.product_id.to_ascii_uppercase();
        let on_console = self
            .games
            .iter()
            .find(|game| tile.installed && game.product_id == tile.product_id);
        let title_id = on_console.map(|game| game.title_id);
        let known = self.details.get(&id).and_then(|details| details.title_id);
        let mut page = GamePage::new(PageGame {
            name: tile.name.clone(),
            // The console's own first.
            title_id: title_id.filter(|id| *id != 0).or(known),
            size: on_console.and_then(|game| game.size),
            installed: tile.installed.then(|| tile.product_id.clone()),
            to_install: tile.to_install,
            cloud: tile.cloud.clone(),
        });
        page.shortcut = self.shortcuts.as_ref().map(|shortcuts| PageShortcut {
            exists: shortcuts.exists(&id, &tile.name),
            done: None,
        });
        page.picked = picked;
        self.page = Some((tile, page));
    }

    /// Shows the games of the last time where none are known yet, so that
    /// the friends' games are found before the library was opened (#262).
    pub(crate) fn fill_from(
        &mut self,
        owned: impl FnOnce() -> Vec<OwnedGame>,
        cloud: impl FnOnce() -> Vec<CloudGame>,
    ) {
        if self.owned.is_empty() && self.console.is_some() {
            self.owned = owned();
        }
        if self.cloud.is_empty() && self.has_cloud() {
            self.cloud = cloud();
        }
        if self.details.is_empty() {
            self.load_details();
        }
    }

    /// The game with the title ID `title`, wherever it can be played or
    /// installed from, whatever the filter hides.
    fn tile_of_title(&self, title: u32) -> Option<Tile> {
        let named: Vec<&str> = self
            .details
            .iter()
            .filter(|(_, details)| details.title_id == Some(title))
            .map(|(id, _)| id.as_str())
            .collect();
        let is = |id: &str| named.iter().any(|named| named.eq_ignore_ascii_case(id));
        let on_console =
            |game: &Game| game.title_id == title || (game.title_id == 0 && is(&game.product_id));
        self.tile_that(on_console, is)
    }

    /// The game with the product ID `product_id`, as
    /// [`LibraryView::tile_of_title`].
    fn tile_of_product(&self, product_id: &str) -> Option<Tile> {
        let is = |id: &str| id.eq_ignore_ascii_case(product_id);
        self.tile_that(|game| is(&game.product_id), is)
    }

    /// The first game that is `on_console`, or whose product ID `is` the one
    /// looked for, on the console, owned or in the cloud.
    fn tile_that(
        &self,
        on_console: impl Fn(&Game) -> bool,
        is: impl Fn(&str) -> bool,
    ) -> Option<Tile> {
        let in_cloud = |id: &str| {
            let mut games = self.cloud.iter();
            games.find(|game| game.product_id.eq_ignore_ascii_case(id))
        };
        let tile = |product_id: &str, name: &str| Tile {
            product_id: product_id.to_owned(),
            name: name.to_owned(),
            installed: false,
            to_install: false,
            cloud: in_cloud(product_id).cloned(),
            art: None,
            size: None,
            last_played: None,
            minutes: None,
        };
        let mut games = self.games.iter();
        if let Some(game) = games.find(|game| on_console(game)) {
            return Some(Tile {
                installed: true,
                size: game.size,
                ..tile(&game.product_id, &game.name)
            });
        }
        if let Some(game) = self.owned.iter().find(|game| is(&game.product_id)) {
            return Some(Tile {
                to_install: true,
                art: game.art.clone(),
                ..tile(&game.product_id, &game.name)
            });
        }
        let game = self.cloud.iter().find(|game| is(&game.product_id))?;
        Some(Tile {
            art: game.art.clone(),
            ..tile(&game.product_id, &game.name)
        })
    }

    /// Draws the friends tab. The game of a friend opens its page, from
    /// which "Back" comes back here (#262).
    pub(crate) fn show_friends(&mut self, ui: &mut egui::Ui) {
        let mut friends = std::mem::take(&mut self.friends);
        let mut pictures = std::mem::take(&mut self.pictures);
        let chosen = friends.show(ui, &mut pictures, |title| {
            self.tile_of_title(title).is_some()
        });
        self.friends = friends;
        self.pictures = pictures;
        if let Some(tile) = chosen.and_then(|title| self.tile_of_title(title)) {
            self.open_tile(tile, false);
            if let Some((_, page)) = &mut self.page {
                page.from_friends = true;
            }
            self.tab = Tab::Library;
            ui.ctx().request_repaint();
        }
    }

    /// Makes the shortcut of `tile`'s game, which plays it `on`, or removes
    /// the one it has.
    fn change_shortcut(
        &self,
        tile: &Tile,
        on: StartsOn<'_>,
        change: ShortcutChange,
    ) -> Option<PageShortcut> {
        let shortcuts = self.shortcuts.as_ref()?;
        // One for each game, whichever place it is played in.
        let id = tile.product_id.to_ascii_uppercase();
        let result = match change {
            ShortcutChange::Create => {
                shortcuts.create(&id, &tile.name, on, self.art_png(tile).as_deref())
            }
            ShortcutChange::Remove => shortcuts.remove(&id, &tile.name),
        };
        if let Err(error) = &result {
            tracing::warn!(%error, ?change, "a game's shortcut was not changed");
        }
        Some(PageShortcut {
            exists: shortcuts.exists(&id, &tile.name),
            done: Some((change, result.is_ok())),
        })
    }

    /// The kept art of `game`, as the PNG that it is.
    fn art_png(&self, game: &Tile) -> Option<Vec<u8>> {
        let own = || {
            let store = self.store.as_ref()?;
            fs::read(store.art_path(&game.product_id)?).ok()
        };
        // One that was just installed has none of its own yet.
        game.installed
            .then(own)
            .flatten()
            .or_else(|| self.cloud_art.as_ref()?.read(&game.product_id))
    }

    /// Gives the game `product_id` the marks `marked`, and keeps them.
    fn mark(&mut self, product_id: &str, marked: Marked) {
        self.marks.set(product_id, marked);
        if let Some(store) = &self.store {
            store.save_marks(&self.marks);
        }
    }

    #[cfg(test)]
    pub(crate) fn mark_favourite(&mut self, product_id: &str) {
        let marked = Marked {
            favourite: true,
            ..Marked::default()
        };
        self.mark(product_id, marked);
    }

    /// Draws the page of a game, whose console is `console`.
    fn show_page(&mut self, ui: &mut egui::Ui, console: Option<&ConsoleEntry>) -> Option<Action> {
        self.start_tiles();
        let (tile, mut page) = self.page.take()?;
        let art = self.texture(ui.ctx(), &tile);
        let name = console.map_or("", |entry| entry.name.as_str());
        let install = GameNow {
            install: self
                .installs
                .state(&tile.product_id, Instant::now())
                .filter(|_| tile.to_install),
            uninstall: self
                .uninstalls
                .get(&tile.product_id.to_ascii_uppercase())
                .copied()
                .filter(|_| tile.installed),
            marked: self.marks.of(&tile.product_id),
            free: self.drives.first().filter(|_| tile.to_install).cloned(),
            standby: console.is_some_and(|entry| entry.power_state == STANDBY),
            turning_on: console.is_some_and(|entry| entry.change == PowerChange::TurningOn),
        };
        let answer = page.show(ui, name, art.as_ref(), install, &mut self.pictures);
        let game = page.game.clone();
        match answer {
            Some(PageAnswer::Back) if page.from_friends => {
                self.tab = Tab::Friends;
                ui.ctx().request_repaint();
                None
            }
            Some(PageAnswer::Back) => {
                if self.marks.of(&tile.product_id).hidden == self.filter.hidden {
                    self.back_to = Some(tile_id(&tile));
                } else {
                    // Its tile is no longer there.
                    self.to_first = true;
                }
                ui.ctx().request_repaint();
                None
            }
            Some(PageAnswer::Mark(marked)) => {
                self.mark(&tile.product_id, marked);
                self.page = Some((tile, page));
                ui.ctx().request_repaint();
                None
            }
            Some(PageAnswer::PickAnother) => {
                let last = tile.art_key();
                self.page = Some((tile, page));
                self.pick(Some(&last), random());
                ui.ctx().request_repaint();
                None
            }
            Some(PageAnswer::Shortcut(change)) => {
                let on = match (&game.installed, console) {
                    (Some(_), Some(console)) => StartsOn::Console(&console.server_id),
                    _ => StartsOn::Cloud,
                };
                page.shortcut = self.change_shortcut(&tile, on, change);
                self.page = Some((tile, page));
                ui.ctx().request_repaint();
                None
            }
            answer => {
                let product_id = tile.product_id.clone();
                self.page = Some((tile, page));
                match answer? {
                    PageAnswer::Install => {
                        let server_id = console?.server_id.clone();
                        self.installs.ask(&product_id);
                        Some(Action::Install {
                            server_id,
                            product_id,
                        })
                    }
                    PageAnswer::Uninstall => {
                        let server_id = console?.server_id.clone();
                        let id = product_id.to_ascii_uppercase();
                        self.uninstalls.insert(id, UninstallState::Running);
                        Some(Action::Uninstall {
                            server_id,
                            product_id,
                        })
                    }
                    PageAnswer::TurnOn => Some(Action::TurnOn(console?.server_id.clone())),
                    PageAnswer::InCloud => game.cloud.map(Action::PlayInCloud),
                    _ => Some(Action::Launch {
                        server_id: console?.server_id.clone(),
                        product_id: game.installed?,
                    }),
                }
            }
        }
    }

    /// The field that finds a game by its name. Ctrl+F, or Y on a
    /// controller, goes to it; Escape or B empties it, and then leaves it;
    /// Enter or Down goes to the first game.
    fn search_field(&mut self, ui: &mut egui::Ui) {
        let find = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::F);
        let mut focus = false;
        if self.filter_panel.is_none() {
            focus = ui.input_mut(|input| input.consume_shortcut(&find))
                || ui.input(|input| input.key_pressed(SEARCH_KEY));
            if back_pressed(ui) && !self.search.is_empty() {
                self.search.clear();
                // Escape took the keyboard from the field.
                focus |= self.searching;
            }
        }
        if self.searching
            && ui.input(|input| {
                input.key_pressed(egui::Key::ArrowDown) || input.key_pressed(egui::Key::Enter)
            })
        {
            self.to_first = true;
        }
        let field = ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .id(search_id())
                .hint_text(text::library_search())
                .background_color(theme::RAISED)
                .desired_width((ui.available_width() - BESIDE_SEARCH).clamp(SEARCH / 2.0, SEARCH)),
        );
        field.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::TextInput, true, text::library_search())
        });
        if focus {
            field.request_focus();
        }
        self.searching = field.has_focus();
    }

    /// The list that chooses the order of the games.
    fn order_list(&mut self, ui: &mut egui::Ui) {
        let before = self.order;
        egui::ComboBox::from_id_salt("library order")
            .width(ORDER)
            .selected_text(order_text(self.order))
            .show_ui(ui, |ui| {
                for order in Order::ALL {
                    ui.selectable_value(&mut self.order, order, order_text(order));
                }
            });
        if self.order != before
            && let Some(store) = &self.store
        {
            store.save_order(self.order);
        }
    }

    /// The button that opens the filter, as X does while no text is typed.
    /// It says how many filters are on.
    fn filter_button(&mut self, ui: &mut egui::Ui) {
        let button = match self.filter.count() {
            0 => ui.button(text::library_filter()),
            count => ui.add(egui::Button::selectable(
                true,
                text::library_filter_on(count),
            )),
        };
        let covered = self.filter_panel.is_some() || egui::Popup::is_any_open(ui.ctx());
        let pressed =
            !covered && !self.searching && ui.input(|input| input.key_pressed(FILTER_KEY));
        if button.clicked() || pressed {
            self.filter_panel = Some(FilterPanel::new());
            ui.ctx().request_repaint();
        }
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

    /// The games, in rows that fill the width. Only the rows on the screen
    /// and one beyond at each side are drawn. Gives the one chosen.
    fn grid(&mut self, ui: &mut egui::Ui) -> Option<Tile> {
        let mut chosen = None;
        let groups = self.groups();
        self.start_tiles();
        let filtered = self.filter.count() > 0;
        if groups.iter().all(|group| group.tiles.is_empty())
            && (filtered || !self.search.is_empty())
        {
            ui.label(theme::quiet(if filtered {
                text::library_no_filter_match()
            } else {
                text::library_no_match()
            }));
            self.to_first = false;
            return None;
        }
        egui::ScrollArea::vertical()
            .id_salt("library")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let (columns, size) = columns(ui.available_width() - SCROLL_BAR);
                let step = size + TILE_NAME + TILE_GAP;
                let rows = |group: &Group| group.tiles.len().div_ceil(columns);
                let height: f32 = groups
                    .iter()
                    .map(|group| group.above() + step * rows(group) as f32)
                    .sum();
                ui.set_height((height - TILE_GAP).max(0.0));
                let area = ui.max_rect();
                let mut near = HashSet::new();
                let mut top = 0.0;
                for group in &groups {
                    if let Some(heading) = group.heading {
                        let rect = egui::Rect::from_min_size(
                            area.min + egui::vec2(0.0, top),
                            egui::vec2(area.width(), GROUP_HEADING - TILE_GAP / 2.0),
                        );
                        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                            ui.label(theme::semibold(heading, theme::HEADING));
                        });
                    }
                    let first = top + group.above();
                    let seen = egui::Rangef::new(viewport.top() - first, viewport.bottom() - first);
                    for row in rows_to_draw(seen, step, rows(group)) {
                        let from = row * columns;
                        let games = &group.tiles[from..group.tiles.len().min(from + columns)];
                        let rect = egui::Rect::from_min_size(
                            area.min + egui::vec2(0.0, first + step * row as f32),
                            egui::vec2(area.width(), size + TILE_NAME),
                        );
                        // The heading comes into view with the first row.
                        let above = if row == 0 { group.above() } else { 0.0 };
                        chosen = ui
                            .scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                                self.row(ui, games, size, above)
                            })
                            .inner
                            .or(chosen.take());
                        near.extend(games.iter().map(Tile::art_key));
                    }
                    top = first + step * rows(group) as f32;
                }
                self.let_go_of_art(&near);
            });
        chosen
    }

    /// The games last played, one row of them. Gives the product ID of the
    /// one chosen.
    pub(crate) fn show_last_played(&mut self, ui: &mut egui::Ui) -> Option<String> {
        self.start_tiles();
        let (columns, size) = columns(ui.available_width());
        // They start on the console at once, so the cloud is not told.
        let tiles: Vec<Tile> = self
            .games
            .iter()
            .filter(|game| !self.marks.of(&game.product_id).hidden)
            .take(columns)
            .map(|game| Tile {
                product_id: game.product_id.clone(),
                name: game.name.clone(),
                installed: true,
                to_install: false,
                cloud: None,
                art: None,
                size: game.size,
                last_played: None,
                minutes: None,
            })
            .collect();
        self.row(ui, &tiles, size, 0.0).map(|tile| tile.product_id)
    }

    /// Before the first tile of a frame.
    fn start_tiles(&mut self) {
        self.decoded = 0;
        self.wanted.clear();
    }

    /// Lets the pictures go that `near`, the tiles drawn, do not show, once
    /// there are many.
    fn let_go_of_art(&mut self, near: &HashSet<ArtKey>) {
        if self.art.len() > HELD_PICTURES {
            self.art.retain(|key, _| near.contains(key));
        }
    }

    /// Draws `tiles` in a row, with the height `above` it to scroll to with
    /// it. Gives the one chosen.
    fn row(&mut self, ui: &mut egui::Ui, tiles: &[Tile], size: f32, above: f32) -> Option<Tile> {
        let mut chosen = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = TILE_GAP;
            for tile in tiles {
                if self.tile(ui, tile, size, above) {
                    chosen = Some(tile.clone());
                }
            }
        });
        chosen
    }

    /// Draws the library of the console shown over the video, in a
    /// session (#212). Gives what came of it.
    pub(crate) fn show_overlay(&mut self, ui: &egui::Ui) -> Overlay {
        let line = self.state_line();
        let heading = |ui: &mut egui::Ui| {
            ui.heading(text::tab_library());
            if let Some(line) = line {
                ui.add_space(12.0);
                ui.label(theme::quiet(line));
            }
        };
        match over_video::show(ui, "session library", heading, |ui| self.grid(ui)) {
            (Some(tile), _) => Overlay::Chosen(tile.product_id),
            (None, true) => Overlay::Closed,
            (None, false) => Overlay::Open,
        }
    }

    /// One game's tile, `size` wide: its art, or its initials, with its
    /// name beneath, and a cloud when it can be played there. Every tile is
    /// the same size, so that the grid lines up (#224). True when chosen.
    fn tile(&mut self, ui: &mut egui::Ui, game: &Tile, size: f32, above: f32) -> bool {
        let texture = self.texture(ui.ctx(), game);
        let favourite = self.marks.of(&game.product_id).favourite;
        ui.allocate_ui_with_layout(
            egui::vec2(size, size + TILE_NAME),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_size(egui::vec2(size, size + TILE_NAME));
                let (_, rect) = ui.allocate_space(egui::Vec2::splat(size));
                let id = tile_id(game);
                let tile = ui.interact(rect, id, egui::Sense::click());
                tile.widget_info(|| {
                    let mut name = game.name.clone();
                    if game.to_install {
                        name = text::library_not_installed_game(&name);
                    }
                    if game.cloud.is_some() {
                        name = text::library_cloud_game(&name);
                    }
                    if favourite {
                        name = text::library_favourite_game(&name);
                    }
                    egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), name)
                });
                if std::mem::take(&mut self.to_first) || self.back_to == Some(id) {
                    self.back_to = None;
                    tile.request_focus();
                }
                if tile.has_focus() && self.scrolled_to != Some(id) {
                    self.scrolled_to = Some(id);
                    let mut wanted = rect.expand(TILE_GAP);
                    wanted.min.y -= above;
                    ui.scroll_to_rect(wanted, None);
                }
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
                if favourite {
                    favourite_icon::paint(ui.painter(), rect);
                }
                if game.cloud.is_some() {
                    cloud_icon::paint(ui.painter(), rect);
                }
                if game.to_install {
                    let state = self.installs.state(&game.product_id, Instant::now());
                    let progress = state.and_then(|state| match state {
                        InstallState::Running { percent, .. }
                        | InstallState::Waiting { percent } => Some(text::game_percent(percent)),
                        InstallState::Asking | InstallState::Starting => {
                            Some(text::game_percent(0))
                        }
                        _ => None,
                    });
                    install_icon::paint(ui.painter(), rect, progress.as_deref());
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

    /// The art of `game`, read and decoded the first time. A game that is not
    /// installed and has no art kept wants it.
    fn texture(&mut self, context: &egui::Context, game: &Tile) -> Option<egui::TextureHandle> {
        if let Some(known) = self.art.get(&game.art_key()).cloned() {
            if known.is_none() {
                self.want(game);
            }
            return known;
        }
        if self.decoded >= DECODES_A_FRAME {
            context.request_repaint();
            return None;
        }
        let png = self.art_png(game);
        self.decoded += usize::from(png.is_some());
        let texture = png.and_then(|png| game_art::decode(&png)).map(|picture| {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [picture.width as usize, picture.height as usize],
                &picture.rgba,
            );
            context.load_texture(
                format!("library art {}", game.product_id),
                image,
                egui::TextureOptions::LINEAR,
            )
        });
        if texture.is_none() {
            self.want(game);
        }
        self.art.insert(game.art_key(), texture.clone());
        texture
    }

    fn want(&mut self, game: &Tile) {
        if let (false, Some(path)) = (game.installed, &game.art) {
            self.wanted.push(WantedArt {
                product_id: game.product_id.clone(),
                path: path.clone(),
            });
        }
    }
}

/// A number that nobody can foresee, for a game to play.
fn random() -> usize {
    uuid::Uuid::new_v4().as_u128() as usize
}

fn order_text(order: Order) -> &'static str {
    match order {
        Order::Default => text::library_order_default(),
        Order::AToZ => text::library_order_a_z(),
        Order::ZToA => text::library_order_z_a(),
        Order::Largest => text::library_order_largest(),
        Order::LastPlayed => text::library_order_last_played(),
        Order::MostPlayed => text::library_order_most_played(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console_install::tests::download;

    fn entry(name: &str, server_id: &str) -> ConsoleEntry {
        ConsoleEntry {
            name: name.to_owned(),
            server_id: server_id.to_owned(),
            console_type: "XboxSeriesX".to_owned(),
            power_state: "On".to_owned(),
            change: crate::console_power::PowerChange::NotAsked,
        }
    }

    fn game(product_id: &str, name: &str) -> Game {
        Game {
            product_id: product_id.to_owned(),
            title_id: 1,
            name: name.to_owned(),
            last_played: None,
            package: None,
            size: None,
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
            egui::CentralPanel::default().show(ui, |ui| action = view.show(ui, entries, None));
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
        let tile = view.tiles().iter().any(|tile| tile.name == text);
        let up = egui::vec2(0.0, if tile { 60.0 } else { 0.0 });
        frame(context, view, entries, click(rect.center() - up)).0
    }

    /// Chooses the game `name` and gives the texts of the page that opens.
    fn open_game(
        context: &egui::Context,
        view: &mut LibraryView,
        entries: &[ConsoleEntry],
        name: &str,
    ) -> Vec<(String, egui::Rect)> {
        let (_, texts) = frame(context, view, entries, Vec::new());
        assert_eq!(click_text(context, view, entries, &texts, name), None);
        assert!(view.page_open(), "{name} opens its page");
        frame(context, view, entries, Vec::new()).1
    }

    /// Presses `button` on the page.
    fn press_button(
        context: &egui::Context,
        view: &mut LibraryView,
        entries: &[ConsoleEntry],
        texts: &[(String, egui::Rect)],
        button: &str,
    ) -> Option<Action> {
        frame(
            context,
            view,
            entries,
            theme::testing::click_on(texts, button),
        )
        .0
    }

    fn launch(product_id: &str) -> Option<Action> {
        Some(Action::Launch {
            server_id: "CONSOLE1".to_owned(),
            product_id: product_id.to_owned(),
        })
    }

    fn view_with(games: Vec<Game>) -> LibraryView {
        LibraryView {
            tab: Tab::Library,
            console: Some("CONSOLE1".to_owned()),
            games,
            ..LibraryView::default()
        }
    }

    fn drive(name: &str, free: u64) -> Drive {
        Drive {
            name: name.to_owned(),
            is_default: true,
            free,
            total: 802_000_000_000,
        }
    }

    #[test]
    fn the_free_space_shows_with_names_only_for_several_drives() {
        let mut view = view_with(vec![game("AAA1", "One")]);
        assert_eq!(view.drive_lines(), [""; 0]);

        view.drives_listed("CONSOLE2", vec![drive("Internal", 1)]);
        assert_eq!(view.drive_lines(), [""; 0], "of another console");

        view.drives_listed("CONSOLE1", vec![drive("Internal", 212_900_000_000)]);
        assert_eq!(view.drive_lines(), ["212 GB free of 802 GB"]);
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert!(
            texts
                .iter()
                .any(|(text, _)| text == "212 GB free of 802 GB")
        );

        view.drives_listed("CONSOLE1", Vec::new());
        assert_eq!(view.drive_lines().len(), 1, "a failure keeps them");

        let two = vec![
            drive("Internal", 212_900_000_000),
            drive("Extra", 1_540_000_000),
        ];
        view.drives_listed("CONSOLE1", two);
        assert_eq!(
            view.drive_lines(),
            [
                "Internal: 212 GB free of 802 GB",
                "Extra: 1.5 GB free of 802 GB"
            ]
        );
        view.open("CONSOLE2");
        assert_eq!(view.drive_lines(), [""; 0]);
    }

    #[test]
    fn favourites_come_first_in_every_order_and_each_group() {
        let favourite = Marked {
            favourite: true,
            hidden: false,
        };
        let cloud_game = |id: &str| CloudGame {
            title_id: id.to_owned(),
            product_id: id.to_owned(),
            name: id.to_owned(),
            art: None,
        };
        let mut view = view_with(vec![game("A", "A"), game("B", "B"), game("C", "C")]);
        view.cloud = vec![cloud_game("X"), cloud_game("b"), cloud_game("Y")];
        view.mark("B", favourite);
        view.mark("Y", favourite);
        let names = |view: &LibraryView| {
            let groups = view.groups().into_iter();
            groups
                .map(|group| {
                    let names = group.tiles.into_iter().map(|tile| tile.name);
                    names.collect::<String>()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&view), ["BYACX"]);
        view.order = Order::ZToA;
        assert_eq!(names(&view), ["YBXCA"]);
        view.order = Order::Default;
        view.show_cloud_games(CloudGames::Split);
        assert_eq!(names(&view), ["BAC", "bYX"]);
    }

    #[test]
    fn a_hidden_game_shows_only_in_the_filter_for_them() {
        let hidden = Marked {
            favourite: false,
            hidden: true,
        };
        let mut view = view_with(vec![game("AAA1", "One"), game("BBB2", "Two")]);
        view.mark("AAA1", hidden);
        let names = |view: &LibraryView| {
            let tiles = view.tiles().into_iter();
            tiles.map(|tile| tile.name).collect::<Vec<_>>()
        };
        assert_eq!(names(&view), ["Two"]);
        let context = theme::new_context();
        let drawn = theme::testing::frame(&context, egui::vec2(1280.0, 720.0), Vec::new(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| view.show_last_played(ui));
        });
        assert!(drawn.iter().any(|(text, _)| text == "Two"));
        assert!(!drawn.iter().any(|(text, _)| text == "One"));

        view.filter.hidden = true;
        assert_eq!(names(&view), ["One"]);

        view.cleared();
        assert!(view.marks.any_hidden(), "clearing the library keeps them");
        view.signed_out();
        assert!(!view.marks.any_hidden());
    }

    #[test]
    fn hiding_a_game_on_its_page_takes_its_tile_away_and_is_kept() {
        let folder = crate::state_file::tests::NewFolder::new("view-marks");
        let store = LibraryStore::in_folder(folder.0.clone());
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = LibraryView {
            store: Some(store.clone()),
            ..view_with(vec![game("AAA1", "One"), game("BBB2", "Two")])
        };
        let texts = open_game(&context, &mut view, &entries, "One");
        assert_eq!(
            press_button(&context, &mut view, &entries, &texts, "Hide"),
            None
        );
        assert!(view.page_open());
        frame(
            &context,
            &mut view,
            &entries,
            crate::ui_pad::events_for_key(egui::Key::Escape),
        );
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert!(!texts.iter().any(|(text, _)| text == "One"), "{texts:?}");

        assert!(LibraryView::new(Some(store), None).marks.of("AAA1").hidden);
    }

    #[cfg(unix)]
    #[test]
    fn a_shortcut_is_made_and_removed_on_the_page() {
        let folder = crate::state_file::tests::NewFolder::new("view-shortcut");
        let menu = seriousx_game_shortcuts::Shortcuts::in_menu_of(&folder.0);
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = LibraryView {
            shortcuts: Some(GameShortcuts::new(menu, "/usr/bin/seriousx".into())),
            ..view_with(vec![game("AAA1", "One")])
        };
        open_game(&context, &mut view, &entries, "One");
        for (button, there) in [("Create shortcut", true), ("Remove shortcut", false)] {
            let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
            press_button(&context, &mut view, &entries, &texts, button);
            let shortcuts = view.shortcuts.as_ref().unwrap();
            assert_eq!(shortcuts.exists("AAA1", "One"), there, "{button}");
        }
    }

    #[test]
    fn the_last_and_the_longest_played_come_first_wherever_they_are() {
        let on_console = |id: &str, title_id, last: Option<&str>| Game {
            title_id,
            last_played: last.map(str::to_owned),
            ..game(id, id)
        };
        let mut view = view_with(vec![
            on_console("A", 1, Some("2026-01-01T00:00:00Z")),
            on_console("B", 2, None),
            on_console("C", 0, Some("2026-03-01T00:00:00Z")),
        ]);
        view.cloud = vec![CloudGame {
            title_id: "X".to_owned(),
            product_id: "X".to_owned(),
            name: "X".to_owned(),
            art: None,
        }];
        let details = GameDetails {
            title_id: Some(4),
            ..GameDetails::default()
        };
        view.details.insert("X".to_owned(), details);
        let names = |view: &LibraryView| {
            let tiles = view.tiles().into_iter().map(|tile| tile.name);
            tiles.collect::<String>()
        };
        assert_eq!(view.take_wanted_history(), None, "not for this order");

        view.order = Order::LastPlayed;
        assert_eq!(names(&view), "CABX", "as the console's list has it");
        let wanted = view.take_wanted_history();
        assert_eq!(wanted, Some(play_history::Wanted::Times));
        let times = [(4, "2026-06-01T00:00:00Z"), (1, "2026-04-01T00:00:00Z")];
        let times = times.map(|(title, time)| (title, time.to_owned()));
        view.history_answered(Ok(play_history::Answer::Times(times.into())));
        assert_eq!(names(&view), "XACB");
        assert_eq!(view.take_wanted_history(), None);

        view.order = Order::MostPlayed;
        let wanted = view.take_wanted_history();
        assert_eq!(wanted, Some(play_history::Wanted::Minutes(vec![1, 4])));
        let minutes = [(1, Some(90)), (4, Some(5))].into();
        view.history_answered(Ok(play_history::Answer::Minutes(minutes)));
        assert_eq!(names(&view), "AXBC");
    }

    #[test]
    fn a_pick_is_one_that_can_be_played_and_not_the_last_one_again() {
        let mut view = view_with(vec![game("AAA1", "One"), game("BBB2", "Two")]);
        view.open_owned(vec![OwnedGame {
            product_id: "CCC3".to_owned(),
            name: "Owned".to_owned(),
            art: None,
        }]);
        let picked = |view: &LibraryView| view.page.as_ref().unwrap().0.name.clone();
        let one = (true, "AAA1".to_owned());
        for random in 0..6 {
            assert!(view.pick(None, random));
            assert_ne!(picked(&view), "Owned");
            assert!(view.pick(Some(&one), random));
            assert_eq!(picked(&view), "Two");
        }
        view.search = "One".to_owned();
        assert!(view.pick(Some(&one), 3), "the only one there is");
        assert_eq!(picked(&view), "One");
        view.page = None;
        view.search = "Owned".to_owned();
        assert!(!view.pick(None, 0));
        assert!(!view.page_open());
    }

    #[test]
    fn the_button_picks_a_game_and_its_page_picks_another() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = view_with(vec![game("AAA1", "One"), game("BBB2", "Two")]);
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        press_button(&context, &mut view, &entries, &texts, "Pick a game");
        let name = |view: &LibraryView| view.page.as_ref().unwrap().1.game.name.clone();
        let first = name(&view);
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        press_button(&context, &mut view, &entries, &texts, "Pick another");
        assert_ne!(name(&view), first);
    }

    #[test]
    fn the_largest_games_come_first() {
        let sized = |id: &str, size| Game {
            size,
            ..game(id, id)
        };
        let mut view = view_with(vec![
            sized("SMALL", Some(1)),
            sized("UNKNOWN", None),
            sized("LARGE", Some(9)),
        ]);
        view.order = Order::Largest;
        let names: Vec<_> = view.tiles().into_iter().map(|tile| tile.name).collect();
        assert_eq!(names, ["LARGE", "SMALL", "UNKNOWN"]);
    }

    #[test]
    fn a_press_on_the_background_over_the_video_shows_nothing() {
        let game = |name: &str| Game {
            product_id: name.to_owned(),
            title_id: 1,
            name: name.to_owned(),
            last_played: None,
            package: None,
            size: None,
        };
        let mut view = view_with(vec![game("One"), game("Two")]);

        theme::testing::only_controls_look_pressed(egui::vec2(1280.0, 720.0), |ui| {
            view.show_overlay(ui);
        });
    }

    #[test]
    fn the_games_show_in_order_and_one_is_played_from_its_page() {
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

        let texts = open_game(&context, &mut view, &entries, "Older");
        assert_eq!(
            view.take_wanted_progress(),
            Some(1),
            "the console's title ID"
        );
        assert_eq!(
            press_button(&context, &mut view, &entries, &texts, "Play on Den"),
            launch("BBB222")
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

    fn cloud_game(product_id: &str, name: &str) -> CloudGame {
        CloudGame {
            title_id: format!("T{product_id}"),
            product_id: product_id.to_owned(),
            name: name.to_owned(),
            art: Some(format!("/image/{product_id}")),
        }
    }

    fn names(view: &LibraryView) -> Vec<(String, bool, bool)> {
        view.tiles()
            .into_iter()
            .map(|tile| (tile.name, tile.installed, tile.cloud.is_some()))
            .collect()
    }

    fn shows(texts: &[(String, egui::Rect)], wanted: &str) -> bool {
        texts.iter().any(|(text, _)| text == wanted)
    }

    fn key(key: egui::Key) -> Vec<egui::Event> {
        crate::ui_pad::events_for_key(key)
    }

    #[test]
    fn the_clouds_games_follow_the_consoles_and_none_shows_twice() {
        let mut view = view_with(vec![game("aaa1", "On both"), game("BBB2", "Installed")]);
        view.cloud = vec![
            cloud_game("CCC3", "Played last"),
            cloud_game("AAA1", "On both"),
            cloud_game("DDD4", "Apple"),
        ];

        assert_eq!(
            names(&view),
            [
                ("On both".to_owned(), true, true),
                ("Installed".to_owned(), true, false),
                ("Played last".to_owned(), false, true),
                ("Apple".to_owned(), false, true),
            ]
        );
        view.search = " APPL".to_owned();
        assert_eq!(names(&view), [("Apple".to_owned(), false, true)]);
    }

    /// A view with a game on both, an installed one and one only in the
    /// cloud, shown as `cloud_games` says.
    fn mixed(cloud_games: CloudGames) -> LibraryView {
        let mut view = view_with(vec![
            game("AAA1", "On both"),
            game("BBB2", "Installed game"),
        ]);
        view.show_cloud_games(cloud_games);
        if view.has_cloud() {
            view.open_cloud(vec![
                cloud_game("AAA1", "On both"),
                cloud_game("CCC3", "Far away"),
            ]);
            view.cloud_updating = false;
        }
        view
    }

    fn details(genres: &[Genre], xbox_one: bool) -> GameDetails {
        GameDetails {
            genres: genres.to_vec(),
            xbox_one,
            ..GameDetails::default()
        }
    }

    fn shown_names(view: &LibraryView) -> Vec<String> {
        names(view).into_iter().map(|(name, ..)| name).collect()
    }

    #[test]
    fn the_filter_and_the_search_both_have_to_match() {
        let mut view = mixed(CloudGames::Show);
        view.details = HashMap::from([
            ("BBB2".to_owned(), details(&[Genre::Sports], true)),
            ("CCC3".to_owned(), details(&[Genre::Sports], false)),
        ]);
        assert_eq!(view.genres(), [Genre::Sports].into());

        view.filter.installed = Some(false);
        assert_eq!(shown_names(&view), ["Far away"]);
        view.filter.installed = Some(true);
        view.filter.cloud = Some(false);
        assert_eq!(shown_names(&view), ["Installed game"]);
        view.filter = Filter {
            genres: [Genre::Sports].into(),
            ..Filter::default()
        };
        assert_eq!(shown_names(&view), ["Installed game", "Far away"]);
        view.search = "far".to_owned();
        assert_eq!(shown_names(&view), ["Far away"]);
        view.filter.xbox_one = true;
        assert_eq!(shown_names(&view), Vec::<String>::new());

        // What the panel does not offer without the cloud is let go.
        view.filter.installed = Some(false);
        view.show_cloud_games(CloudGames::Hide);
        assert_eq!(view.filter.installed, None);
    }

    #[test]
    fn the_games_are_ordered_within_their_groups_and_the_order_is_kept() {
        let folder = crate::state_file::tests::NewFolder::new("library-order");
        let store = || Some(LibraryStore::in_folder(folder.0.clone()));
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = mixed(CloudGames::Show);
        view.store = store();
        assert_eq!(
            shown_names(&view),
            ["On both", "Installed game", "Far away"]
        );

        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        click_text(&context, &mut view, &entries, &texts, "Default order");
        frame(&context, &mut view, &entries, Vec::new());
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        click_text(&context, &mut view, &entries, &texts, "A to Z");
        assert_eq!(
            shown_names(&view),
            ["Far away", "Installed game", "On both"]
        );

        let mut next = LibraryView::new(store(), None);
        assert_eq!(next.order, Order::Default, "only the tab takes it");
        next.restore_order();
        assert_eq!(next.order, Order::AToZ);

        view.show_cloud_games(CloudGames::Split);
        view.order = Order::ZToA;
        let groups: Vec<Vec<String>> = view
            .groups()
            .into_iter()
            .map(|group| group.tiles.into_iter().map(|tile| tile.name).collect())
            .collect();
        assert_eq!(
            groups,
            [["On both", "Installed game"], ["On both", "Far away"]]
        );
    }

    #[test]
    fn the_filter_opens_from_its_button_or_x_and_is_set_and_cleared() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = mixed(CloudGames::Show);
        // A new area is drawn from its second frame.
        let settle = |view: &mut LibraryView| {
            frame(&context, view, &entries, Vec::new());
            frame(&context, view, &entries, Vec::new()).1
        };
        let press = |view: &mut LibraryView, texts: &[(String, egui::Rect)], button: &str| {
            let events = theme::testing::click_on(texts, button);
            assert_eq!(frame(&context, view, &entries, events).0, None);
            settle(view)
        };

        let texts = settle(&mut view);
        let texts = press(&mut view, &texts, "Filter");
        assert!(shows(&texts, "Not installed"), "{texts:?}");
        assert!(!shows(&texts, "Genre"), "no game has one");
        let texts = press(&mut view, &texts, "Not installed");
        assert_eq!(view.filter.installed, Some(false));
        let texts = press(&mut view, &texts, "Plays on Xbox One");
        assert!(shows(&texts, "Filter (2)"), "{texts:?}");
        assert!(shows(&texts, "No game matches the filter."), "{texts:?}");
        press(&mut view, &texts, "Clear filters");
        assert_eq!(view.filter, Filter::default());
        frame(&context, &mut view, &entries, key(egui::Key::Escape));
        assert_eq!(view.filter_panel, None);

        // On the controller: X, right to "Installed", A, and B.
        frame(&context, &mut view, &entries, key(FILTER_KEY));
        settle(&mut view);
        for pressed in [egui::Key::ArrowRight, egui::Key::Enter, egui::Key::Escape] {
            frame(&context, &mut view, &entries, key(pressed));
            settle(&mut view);
        }
        assert_eq!(view.filter.installed, Some(true));
        assert_eq!(view.filter_panel, None);

        // An x in the search is a letter.
        frame(&context, &mut view, &entries, key(SEARCH_KEY));
        settle(&mut view);
        frame(&context, &mut view, &entries, key(FILTER_KEY));
        assert_eq!(view.filter_panel, None);
    }

    #[test]
    fn split_shows_the_clouds_games_under_a_heading_of_their_own() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = mixed(CloudGames::Split);
        let lowest = |texts: &[(String, egui::Rect)], wanted: &str| {
            let tops = texts.iter().filter(|(text, _)| text == wanted);
            tops.map(|(_, rect)| rect.top()).reduce(f32::max)
        };

        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        let tops: Vec<f32> = ["Installed", "Installed game", "In the cloud", "On both"]
            .into_iter()
            .map(|text| lowest(&texts, text).unwrap_or_else(|| panic!("{text}: {texts:?}")))
            .collect();
        assert!(tops.is_sorted(), "{tops:?}");
        assert_eq!(lowest(&texts, "Far away"), Some(tops[3]));
        assert_eq!(
            names(&view),
            [
                ("On both".to_owned(), true, false),
                ("Installed game".to_owned(), true, false),
                ("On both".to_owned(), false, true),
                ("Far away".to_owned(), false, true),
            ],
            "one on both is in both, with a cloud only in the cloud's"
        );
        // The installed one starts only on the console.
        let page = open_game(&context, &mut view, &entries, "On both");
        assert!(shows(&page, "Play on Den") && !shows(&page, "Play in the cloud"));
        view.page = None;

        // Down goes from one group to the other.
        frame(&context, &mut view, &entries, key(SEARCH_KEY));
        for _ in 0..2 {
            frame(&context, &mut view, &entries, key(egui::Key::ArrowDown));
            frame(&context, &mut view, &entries, Vec::new());
        }
        frame(&context, &mut view, &entries, key(egui::Key::Enter));
        let (_, page) = view.page.take().expect("the cloud's game was chosen");
        assert_eq!(page.game.name, "On both");
        assert_eq!(page.game.installed, None, "it starts only in the cloud");

        // The filter goes by the game, not by its place.
        view.filter.installed = Some(false);
        assert_eq!(shown_names(&view), ["Far away"]);
        view.filter.installed = None;
        view.filter.cloud = Some(false);
        assert_eq!(shown_names(&view), ["Installed game"]);
        view.filter.cloud = None;

        // The search covers both, and an empty group has no heading.
        view.search = "far".to_owned();
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert!(shows(&texts, "Far away") && shows(&texts, "In the cloud"));
        assert!(!shows(&texts, "Installed"), "{texts:?}");
        view.search = "nothing".to_owned();
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert!(shows(&texts, "No game with that name."), "{texts:?}");
    }

    #[test]
    fn shown_together_the_games_have_no_headings() {
        let context = theme::new_context();
        let mut view = mixed(CloudGames::Show);
        let (_, texts) = frame(&context, &mut view, &[entry("Den", "CONSOLE1")], Vec::new());
        assert!(shows(&texts, "Far away"));
        assert!(!shows(&texts, "Installed") && !shows(&texts, "In the cloud"));
    }

    #[test]
    fn hidden_the_clouds_games_leave_no_trace_and_none_asks() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = mixed(CloudGames::Hide);
        assert!(!view.has_cloud(), "not asked for");
        assert_eq!(
            names(&view),
            [
                ("On both".to_owned(), true, false),
                ("Installed game".to_owned(), true, false),
            ]
        );
        let texts = open_game(&context, &mut view, &entries, "On both");
        assert!(!shows(&texts, "Play in the cloud"), "{texts:?}");
        assert_eq!(
            press_button(&context, &mut view, &entries, &texts, "Play on Den"),
            launch("AAA1")
        );
    }

    #[test]
    fn hiding_forgets_the_clouds_games_and_showing_them_asks_again() {
        let mut view = mixed(CloudGames::Show);
        assert!(!view.show_cloud_games(CloudGames::Split), "still there");
        view.cloud_updating = true;
        assert!(!view.show_cloud_games(CloudGames::Hide));
        assert_eq!(names(&view).len(), 2);
        assert_eq!(view.tab_line(None), None, "nothing is waited for");
        assert!(view.show_cloud_games(CloudGames::Split));
    }

    #[test]
    fn the_kept_cloud_games_show_while_the_new_are_asked_for() {
        let mut view = view_with(vec![game("AAA1", "Installed")]);
        assert_eq!(view.tab_line(None), None);

        view.open_cloud(vec![cloud_game("CCC3", "Kept")]);
        assert_eq!(view.tab_line(None), Some("Updating the library"));
        assert_eq!(names(&view).len(), 2);

        // A failure leaves what shows.
        view.cloud_listed(Err(Some("Not today.")));
        assert_eq!(view.tab_line(None), Some("Not today."));
        assert_eq!(names(&view).len(), 2);

        view.open_cloud(Vec::new());
        view.cloud_listed(Err(None));
        assert_eq!(view.tab_line(None), None, "no cloud gaming, no line");
        assert_eq!(names(&view).len(), 1);

        view.cloud_listed(Ok(vec![cloud_game("DDD4", "New")]));
        assert_eq!(names(&view)[1].0, "New");
        view.cleared();
        assert_eq!(names(&view), []);
    }

    fn owned_game(product_id: &str, name: &str) -> OwnedGame {
        OwnedGame {
            product_id: product_id.to_owned(),
            name: name.to_owned(),
            art: Some("/image/x".to_owned()),
        }
    }

    #[test]
    fn owned_games_follow_the_installed_ones_once() {
        let mut view = view_with(vec![game("aaa1", "Installed"), game("BBB2", "Both")]);
        view.cloud = vec![cloud_game("BBB2", "Both"), cloud_game("CCC3", "Owned")];
        view.cloud.push(cloud_game("DDD4", "Cloud"));
        view.owned = vec![
            owned_game("EEE5", "Another"),
            owned_game("BBB2", "Both"),
            owned_game("AAA1", "Installed"),
            owned_game("CCC3", "Owned"),
        ];
        let shown = |view: &LibraryView| -> Vec<(String, bool, bool)> {
            view.groups()
                .into_iter()
                .flat_map(|group| group.tiles)
                .map(|tile| (tile.name, tile.to_install, tile.cloud.is_some()))
                .collect()
        };
        let tile = |name: &str, to_install, cloud| (name.to_owned(), to_install, cloud);
        assert_eq!(
            shown(&view),
            [
                tile("Installed", false, false),
                tile("Both", false, true),
                tile("Another", true, false),
                tile("Owned", true, true),
                tile("Cloud", false, true),
            ]
        );
        view.filter.installed = Some(false);
        view.filter.cloud = Some(false);
        assert_eq!(shown(&view), [tile("Another", true, false)]);
        view.filter = Filter::default();

        view.show_cloud_games(CloudGames::Split);
        let groups: Vec<_> = view
            .groups()
            .iter()
            .map(|group| (group.heading.unwrap(), group.tiles.len()))
            .collect();
        assert_eq!(
            groups,
            [
                (text::library_installed(), 2),
                (text::filter_not_installed(), 2),
                (text::library_in_cloud(), 3),
            ]
        );
        view.filter.installed = Some(false);
        view.show_cloud_games(CloudGames::Hide);
        assert_eq!(
            shown(&view),
            [tile("Another", true, false), tile("Owned", true, false)],
            "the filter stays, as it still leaves games out"
        );
    }

    #[test]
    fn an_owned_game_is_installed_from_its_page_and_then_played() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = view_with(vec![game("BBB2", "Older")]);
        view.open("CONSOLE1");
        view.owned = vec![owned_game("AAA1", "New one")];
        assert!(view.take_owned_wanted());
        assert!(!view.take_owned_wanted(), "once each time it opens");
        let now = Instant::now();
        assert_eq!(view.take_installs_due(now).as_deref(), Some("CONSOLE1"));
        view.installs_answered("CONSOLE1", Ok(Vec::new()), now);

        let texts = open_game(&context, &mut view, &entries, "New one");
        assert_eq!(
            press_button(&context, &mut view, &entries, &texts, "Install on Den"),
            Some(Action::Install {
                server_id: "CONSOLE1".to_owned(),
                product_id: "AAA1".to_owned(),
            })
        );
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert!(shows(&texts, text::install_asking()), "{texts:?}");
        assert!(!shows(&texts, "Install on Den"), "{texts:?}");
        view.installs.taken("CONSOLE1", "AAA1", Ok(()), now);
        view.take_installs_due(now);
        let running = download("AAA1", "1", "Running", 429.0);
        view.installs_answered("CONSOLE1", Ok(vec![running]), now);
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert!(shows(&texts, "Installing: 42 %"), "{texts:?}");
        press_button(&context, &mut view, &entries, &texts, "Back");
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert!(shows(&texts, "42 %"), "on the tile too: {texts:?}");

        open_game(&context, &mut view, &entries, "New one");
        let games = vec![game("AAA1", "New one"), game("BBB2", "Older")];
        view.listed("CONSOLE1", Ok(games));
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert_eq!(
            press_button(&context, &mut view, &entries, &texts, "Play on Den"),
            launch("AAA1")
        );
    }

    #[test]
    fn a_game_is_uninstalled_from_its_page_and_then_offered_again() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let now = Instant::now();
        let start = |view: &mut LibraryView, name: &str| {
            open_game(&context, view, &entries, name);
            let (_, page) = view.page.as_ref().unwrap();
            assert!(page.game.installed.is_some());
        };
        let mut view = view_with(vec![game("AAA1", "Owned"), game("BBB2", "On a disc")]);
        view.owned = vec![owned_game("AAA1", "Owned")];

        start(&mut view, "Owned");
        view.uninstalls
            .insert("AAA1".to_owned(), UninstallState::Running);
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert!(shows(&texts, text::uninstall_running()), "{texts:?}");
        let failed = Err(UninstallError::WhichCopy);
        view.uninstalled("CONSOLE1", "AAA1", failed, now);
        assert!(view.take_relist() && !view.take_relist(), "once");
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert!(shows(&texts, text::uninstall_which_copy()), "{texts:?}");
        view.uninstalled("OTHER", "AAA1", Ok(()), now);
        assert_eq!(view.games.len(), 2, "another console's");

        view.uninstalled("CONSOLE1", "AAA1", Ok(()), now);
        assert!(view.take_relist());
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert!(shows(&texts, "Install on Den"), "{texts:?}");
        assert!(!shows(&texts, "Uninstall"), "{texts:?}");
        view.page = None;

        start(&mut view, "On a disc");
        view.uninstalled("CONSOLE1", "BBB2", Ok(()), now);
        assert!(!view.page_open(), "nothing is left to do with it");
        assert!(view.games.is_empty());
    }

    #[test]
    fn without_a_console_or_owned_games_nothing_is_offered_to_install() {
        let context = theme::new_context();
        let mut view = view_with(Vec::new());
        view.open("CONSOLE1");
        assert_eq!(view.take_installs_due(Instant::now()), None);
        view.open_owned(vec![owned_game("AAA1", "New one")]);
        view.owned_listed(Err(ApiError::Refused));
        view.updating = false;
        let (_, texts) = frame(&context, &mut view, &[entry("Den", "CONSOLE1")], Vec::new());
        assert!(shows(&texts, "New one"), "those of before stay");
        assert!(shows(&texts, text::library_owned_not_listed()), "{texts:?}");
        let (_, texts) = frame(&context, &mut view, &[], Vec::new());
        assert!(!shows(&texts, "New one"), "{texts:?}");
    }

    #[test]
    fn a_game_is_played_where_it_is_and_b_goes_back_to_its_tile() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = view_with(vec![game("AAA1", "On both")]);
        view.cloud = vec![
            cloud_game("AAA1", "On both"),
            cloud_game("CCC3", "Far away"),
        ];
        view.details = HashMap::from([(
            "CCC3".to_owned(),
            GameDetails {
                title_id: Some(33),
                ..GameDetails::default()
            },
        )]);
        let in_cloud = |id: &str, name: &str| Some(Action::PlayInCloud(cloud_game(id, name)));
        let press = |view: &mut LibraryView, texts: &[(String, egui::Rect)], button: &str| {
            press_button(&context, view, &entries, texts, button)
        };

        let texts = open_game(&context, &mut view, &entries, "Far away");
        assert_eq!(view.take_wanted_progress(), Some(33), "the catalogue's");
        assert!(
            shows(&texts, "Playing in the cloud uses your cloud playtime."),
            "{texts:?}"
        );
        assert!(!shows(&texts, "Play on Den"), "{texts:?}");
        assert_eq!(
            press(&mut view, &texts, "Play in the cloud"),
            in_cloud("CCC3", "Far away")
        );
        // The page stays until the caller starts the session.
        frame(&context, &mut view, &entries, key(egui::Key::Escape));
        assert!(!view.page_open());
        frame(&context, &mut view, &entries, Vec::new());
        // The focus is on the tile again: A opens the page, and A plays.
        frame(&context, &mut view, &entries, key(egui::Key::Enter));
        frame(&context, &mut view, &entries, Vec::new());
        let (action, _) = frame(&context, &mut view, &entries, key(egui::Key::Enter));
        assert_eq!(action, in_cloud("CCC3", "Far away"));
        frame(&context, &mut view, &entries, key(egui::Key::Escape));

        let texts = open_game(&context, &mut view, &entries, "On both");
        assert_eq!(
            press(&mut view, &texts, "Play in the cloud"),
            in_cloud("AAA1", "On both")
        );
        assert_eq!(press(&mut view, &texts, "Play on Den"), launch("AAA1"));
        press(&mut view, &texts, "Back");
        assert!(!view.page_open());

        // Going to the tab again shows the grid.
        open_game(&context, &mut view, &entries, "On both");
        view.open("CONSOLE1");
        assert!(!view.page_open());
    }

    #[test]
    fn without_a_console_the_clouds_games_show() {
        let context = theme::new_context();
        let mut view = view_with(vec![game("AAA1", "Gone")]);
        let show = |view: &mut LibraryView| {
            theme::testing::frame(&context, egui::vec2(1280.0, 720.0), Vec::new(), |ui| {
                view.show(ui, &[], Some("No consoles."));
            })
        };
        assert!(shows(&show(&mut view), "No consoles."));

        view.cloud = vec![cloud_game("CCC3", "Far away")];
        let texts = show(&mut view);
        assert!(shows(&texts, "Far away"), "{texts:?}");
        assert!(!shows(&texts, "Gone"), "{texts:?}");
    }

    #[test]
    fn the_search_is_reached_and_left_with_the_keyboard_and_the_controller() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = view_with(vec![game("AAA1", "Contoso Racing"), game("BBB2", "Quest")]);
        let press = |view: &mut LibraryView, events| {
            frame(&context, view, &entries, events);
            frame(&context, view, &entries, Vec::new()).1
        };
        let find = egui::Event::Key {
            key: egui::Key::F,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        for opens in [vec![find], key(SEARCH_KEY)] {
            press(&mut view, opens);
            assert!(view.searching);
            let texts = press(&mut view, vec![egui::Event::Text("QUE".to_owned())]);
            assert!(shows(&texts, "Quest") && !shows(&texts, "Contoso Racing"));
            let texts = press(&mut view, vec![egui::Event::Text("x".to_owned())]);
            assert!(shows(&texts, "No game with that name."), "{texts:?}");

            let texts = press(&mut view, key(egui::Key::Escape));
            assert!(shows(&texts, "Contoso Racing"), "emptied: {texts:?}");
            assert!(view.searching, "and stays");
            press(&mut view, key(egui::Key::Escape));
            assert!(!view.searching, "and is left");
        }

        // Down goes to the first game, which A then starts.
        press(&mut view, key(SEARCH_KEY));
        press(&mut view, vec![egui::Event::Text("ques".to_owned())]);
        press(&mut view, key(egui::Key::ArrowDown));
        assert!(!view.searching);
        press(&mut view, key(egui::Key::Enter));
        let (action, _) = frame(&context, &mut view, &entries, key(egui::Key::Enter));
        assert_eq!(action, launch("BBB2"));
    }

    #[test]
    fn only_the_rows_near_the_screen_are_drawn_and_want_art() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = view_with(vec![game("AAA1", "Installed")]);
        view.cloud = (0..500)
            .map(|n| cloud_game(&format!("C{n:03}"), &format!("Game {n:03}")))
            .collect();
        view.cloud[1].art = None;
        frame(&context, &mut view, &entries, Vec::new());
        let wanted = view.take_wanted();
        let ids: Vec<&str> = wanted.iter().map(|art| art.product_id.as_str()).collect();
        assert_eq!(
            ids[..2],
            ["C000", "C002"],
            "not the console's, nor one without"
        );
        // Seven to a row at this size: at most three rows show, and one more.
        assert!((7..=28).contains(&ids.len()), "{}", ids.len());
        assert_eq!(wanted[0].path, "/image/C000");
    }

    #[test]
    fn the_focus_goes_down_the_whole_list_and_the_list_follows() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = view_with(Vec::new());
        view.cloud = (0..100)
            .map(|n| cloud_game(&format!("C{n:03}"), &format!("Game {n:03}")))
            .collect();
        frame(&context, &mut view, &entries, key(SEARCH_KEY));
        frame(&context, &mut view, &entries, Vec::new());
        for _ in 0..40 {
            frame(&context, &mut view, &entries, key(egui::Key::ArrowDown));
            // The list scrolls for a while after a step.
            for _ in 0..20 {
                frame(&context, &mut view, &entries, Vec::new());
            }
        }
        let (_, texts) = frame(&context, &mut view, &entries, Vec::new());
        assert!(shows(&texts, "Game 099"), "{texts:?}");
        let focused = context.memory(|memory| memory.focused()).unwrap();
        let rect = context.read_response(focused).unwrap().rect;
        assert!(rect.bottom() <= 720.0 && rect.top() >= 0.0, "{rect:?}");
    }

    #[test]
    fn a_tile_that_plays_in_the_cloud_says_so_to_a_screen_reader() {
        let context = theme::new_context();
        context.enable_accesskit();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = view_with(vec![game("AAA1", "On both"), game("BBB2", "Installed")]);
        view.cloud = vec![
            cloud_game("AAA1", "On both"),
            cloud_game("CCC3", "Far away"),
        ];
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..egui::RawInput::default()
        };
        let mut output = context.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                view.show(ui, &entries, None);
            });
        });
        output.textures_delta.clear();
        let update = output.platform_output.accesskit_update.unwrap();
        let buttons: Vec<&str> = update
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == egui::accesskit::Role::Button)
            .filter_map(|(_, node)| node.label())
            .collect();
        for name in ["On both, Cloud", "Installed", "Far away, Cloud"] {
            assert!(buttons.contains(&name), "{name}: {buttons:?}");
        }
    }

    #[test]
    #[ignore = "measures the time to draw 1000 games; run it in a release build"]
    fn a_thousand_games_are_drawn_in_time() {
        let context = theme::new_context();
        let entries = [entry("Den", "CONSOLE1")];
        let mut view = view_with(
            (0..500)
                .map(|n| game(&format!("C{n:03}"), &format!("Installed game {n:03}")))
                .collect(),
        );
        view.cloud = (250..1250)
            .map(|n| cloud_game(&format!("C{n:03}"), &format!("Cloud game {n:03}")))
            .collect();
        // The slowest: every game is compared, sorted and shown.
        view.order = Order::ZToA;
        view.filter.xbox_one = true;
        view.details = (0..1250)
            .map(|n| (format!("C{n:03}"), details(&[Genre::Sports], true)))
            .collect();
        for _ in 0..10 {
            frame(&context, &mut view, &entries, Vec::new());
        }
        let mut times: Vec<std::time::Duration> = (0..500)
            .map(|_| {
                let start = std::time::Instant::now();
                frame(&context, &mut view, &entries, Vec::new());
                start.elapsed()
            })
            .collect();
        times.sort();
        println!("median {:?}, 99th percentile {:?}", times[250], times[495]);
        assert!(times[495] < std::time::Duration::from_millis(4));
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
        let mut view = LibraryView::new(Some(store), None);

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

    /// A library with a game of each place, whose title IDs are 1 to 3.
    fn of_each_place() -> LibraryView {
        let mut view = view_with(vec![game("ONE", "Installed")]);
        view.owned = vec![OwnedGame {
            product_id: "TWO".to_owned(),
            name: "Owned".to_owned(),
            art: None,
        }];
        view.cloud = vec![cloud_game("three", "Cloud"), cloud_game("two", "Owned")];
        for (id, title_id) in [("TWO", 2), ("THREE", 3), ("GONE", 4)] {
            let details = GameDetails {
                title_id: Some(title_id),
                ..GameDetails::default()
            };
            view.details.insert(id.to_owned(), details);
        }
        view
    }

    #[test]
    fn a_title_is_found_wherever_its_game_is() {
        let mut view = of_each_place();
        // What the grid shows does not matter.
        view.search = "nothing".to_owned();
        let found = |title| {
            let tile = view.tile_of_title(title)?;
            Some((
                tile.name,
                tile.installed,
                tile.to_install,
                tile.cloud.is_some(),
            ))
        };
        assert_eq!(found(1), Some(("Installed".to_owned(), true, false, false)));
        assert_eq!(found(2), Some(("Owned".to_owned(), false, true, true)));
        assert_eq!(found(3), Some(("Cloud".to_owned(), false, false, true)));
        assert_eq!(found(4), None, "not in the library any more");
        assert_eq!(found(5), None);
    }

    #[test]
    fn the_games_of_the_last_time_fill_only_what_is_not_known() {
        let full = of_each_place();
        let mut view = view_with(Vec::new());
        view.fill_from(|| full.owned.clone(), || full.cloud.clone());
        assert_eq!((view.owned.len(), view.cloud.len()), (1, 2));
        view.fill_from(|| panic!("known"), || panic!("known"));

        let mut hides = view_with(Vec::new());
        hides.show_cloud_games(CloudGames::Hide);
        hides.console = None;
        hides.fill_from(|| panic!("no console"), || panic!("hidden"));
    }

    #[test]
    fn a_friends_game_opens_and_back_returns_to_the_friends() {
        let context = theme::new_context();
        let mut view = of_each_place();
        view.tab = Tab::Friends;
        let friends = |game| {
            let plays = |name: &str, game| crate::friends::Friend {
                game,
                ..crate::friends_view::tests::friend(name, true, Some("Something"))
            };
            Ok(vec![plays("Ann", Some(99)), plays("Max", game)])
        };
        view.friends.answered(friends(Some(3)), Instant::now());
        let size = egui::vec2(1280.0, 720.0);
        let show = |view: &mut LibraryView, events| {
            theme::testing::frame(&context, size, events, |ui| match view.tab {
                Tab::Friends => view.show_friends(ui),
                _ => {
                    view.show(ui, &[], None);
                }
            })
        };
        let texts = show(&mut view, Vec::new());
        let see = |texts: &[(String, egui::Rect)]| {
            let label = text::friends_see_game();
            texts.iter().filter(|(text, _)| text == label).count()
        };
        assert_eq!(see(&texts), 1, "only the game that is here: {texts:?}");
        assert!(view.friends.plays_known);

        // One whose game is not here cannot be chosen.
        show(&mut view, theme::testing::click_on(&texts, "Ann"));
        assert!(view.page.is_none());
        show(&mut view, theme::testing::click_on(&texts, "Max"));
        assert_eq!(view.tab, Tab::Library);
        assert_eq!(view.page.as_ref().unwrap().0.name, "Cloud");
        show(&mut view, Vec::new());
        show(&mut view, crate::ui_pad::events_for_key(egui::Key::Escape));
        assert_eq!(view.tab, Tab::Friends);
        assert!(view.page.is_none());

        // The friend has the focus again, for the controller.
        show(&mut view, Vec::new());
        show(&mut view, crate::ui_pad::events_for_key(egui::Key::Enter));
        assert_eq!(view.tab, Tab::Library);
        show(&mut view, crate::ui_pad::events_for_key(egui::Key::Escape));

        view.friends.answered(friends(None), Instant::now());
        let texts = show(&mut view, Vec::new());
        assert_eq!(see(&texts), 0, "the friend plays no more");
        show(&mut view, crate::ui_pad::events_for_key(egui::Key::Enter));
        assert_eq!(view.tab, Tab::Friends);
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
            view.art.insert((true, format!("P{index}")), Some(texture));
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
