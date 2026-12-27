//! The library kept on disk (#212,
//! [record](../../../docs/decisions/library.md)): the games of each
//! console, in `library.json`, and their art, in `art/`, both in the
//! client's state folder, so the grid shows at once. "Clear library"
//! deletes both.
//!
//! They say what the user plays: the folder is the user's alone on Unix,
//! and nothing of them is logged beyond a failure's kind.

use std::{collections::BTreeMap, io, path::PathBuf};

use serde::{Deserialize, Serialize};
use seriousx_signalling::is_product_id;

use crate::{
    console_library::Game, game_details::DetailsStore, library_filter::Order, library_marks::Marks,
    state_file, user_dirs, window_mode,
};

/// The list's file name, in the client's state folder.
const FILE_NAME: &str = "library.json";
/// The art's folder name, in the client's state folder.
const ART_FOLDER: &str = "art";

/// The name of the file with the order of the games (#247).
const VIEW_FILE_NAME: &str = "library-view.json";

/// What `library-view.json` holds.
#[derive(Debug, Default, Serialize, Deserialize)]
struct View {
    order: Order,
}

/// What `library.json` holds.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Library {
    /// The games of each console, by server ID, last played first.
    consoles: BTreeMap<String, Vec<Game>>,
}

/// The library in one folder.
#[derive(Debug, Clone)]
pub(crate) struct LibraryStore {
    folder: PathBuf,
}

impl LibraryStore {
    /// The library in the user's state folder, if the system names one.
    pub(crate) fn in_state_folder() -> Option<Self> {
        user_dirs::user_state_dir(crate::user_dirs::environment)
            .map(|dir| Self::in_folder(dir.join("seriousx")))
    }

    /// The library in `folder`.
    pub(crate) fn in_folder(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// The games kept for the console `server_id`; none when there are
    /// none, or the file cannot be read.
    pub(crate) fn games(&self, server_id: &str) -> Vec<Game> {
        self.load().consoles.remove(server_id).unwrap_or_default()
    }

    /// Keeps `games` as the console `server_id`'s.
    pub(crate) fn save_games(&self, server_id: &str, games: &[Game]) -> io::Result<()> {
        let mut library = self.load();
        library
            .consoles
            .insert(server_id.to_owned(), games.to_vec());
        self.save(&library)
    }

    /// The details of the games, in the same folder.
    pub(crate) fn details(&self) -> DetailsStore {
        DetailsStore::in_folder(&self.folder)
    }

    /// The order that the user chose for the games.
    pub(crate) fn order(&self) -> Order {
        state_file::load::<View>(&self.folder.join(VIEW_FILE_NAME)).order
    }

    /// Keeps `order` for the next start. A failure is only logged.
    pub(crate) fn save_order(&self, order: Order) {
        let file = self.folder.join(VIEW_FILE_NAME);
        if let Err(error) = state_file::save(&file, &View { order }) {
            tracing::info!(kind = ?error.kind(), "the library's order could not be kept");
        }
    }

    /// The user's marks on the games (#256).
    pub(crate) fn marks(&self) -> Marks {
        Marks::load(&self.folder)
    }

    /// Keeps `marks`. A failure is only logged.
    pub(crate) fn save_marks(&self, marks: &Marks) {
        marks.save(&self.folder);
    }

    /// Deletes the marks, as the user signs out.
    pub(crate) fn delete_marks(&self) -> io::Result<()> {
        Marks::delete(&self.folder)
    }

    /// The product IDs of every game kept, of any console.
    pub(crate) fn product_ids(&self) -> Vec<String> {
        self.load()
            .consoles
            .into_values()
            .flatten()
            .map(|game| game.product_id)
            .collect()
    }

    /// Where the art of the game `product_id` is kept. Product IDs are
    /// letters and digits, so the path stays in the art folder.
    pub(crate) fn art_path(&self, product_id: &str) -> Option<PathBuf> {
        is_product_id(product_id).then(|| self.art_folder().join(format!("{product_id}.png")))
    }

    /// The art folder.
    pub(crate) fn art_folder(&self) -> PathBuf {
        self.folder.join(ART_FOLDER)
    }

    /// Keeps `png` as the art of the game `product_id`.
    pub(crate) fn save_art(&self, product_id: &str, png: &[u8]) -> io::Result<()> {
        let path = self
            .art_path(product_id)
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        window_mode::folder_builder().create(self.art_folder())?;
        state_file::write_private(&path, png)
    }

    /// Deletes the list and the art. Nothing to delete is not an error.
    pub(crate) fn clear(&self) -> io::Result<()> {
        state_file::delete(&self.file())?;
        state_file::delete_folder(&self.art_folder())
    }

    fn file(&self) -> PathBuf {
        self.folder.join(FILE_NAME)
    }

    /// The library on disk: empty when there is none, and, with a note in
    /// the log, when the file cannot be read or parsed. Games whose
    /// product ID is not letters and digits are left out.
    fn load(&self) -> Library {
        let mut library: Library = state_file::load(&self.file());
        for games in library.consoles.values_mut() {
            games.retain(|game| is_product_id(&game.product_id));
        }
        library
    }

    fn save(&self, library: &Library) -> io::Result<()> {
        state_file::save(&self.file(), library)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::state_file::tests::NewFolder;

    fn game(product_id: &str, name: &str) -> Game {
        Game {
            product_id: product_id.to_owned(),
            title_id: 1,
            name: name.to_owned(),
            last_played: Some("2024-06-01T10:00:00Z".to_owned()),
            package: Some("Contoso.Game_8wekyb3d8bbwe".to_owned()),
            size: None,
        }
    }

    #[test]
    fn games_are_kept_for_each_console_and_no_temporary_file_is_left() {
        let folder = NewFolder::new("library-round-trip");
        let store = LibraryStore::in_folder(folder.0.clone());

        store
            .save_games("CONSOLE1", &[game("AAA", "A"), game("BBB", "B")])
            .unwrap();
        store.save_games("CONSOLE2", &[game("CCC", "C")]).unwrap();
        store.save_games("CONSOLE1", &[game("BBB", "B")]).unwrap();

        assert_eq!(store.games("CONSOLE1"), [game("BBB", "B")]);
        assert_eq!(store.games("CONSOLE2"), [game("CCC", "C")]);
        assert_eq!(store.games("CONSOLE3"), []);
        let mut ids = store.product_ids();
        ids.sort();
        assert_eq!(ids, ["BBB", "CCC"]);
        let names: Vec<_> = fs::read_dir(&folder.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, [FILE_NAME]);
    }

    #[test]
    fn a_broken_file_counts_as_empty_and_is_replaced() {
        let folder = NewFolder::new("library-broken");
        let store = LibraryStore::in_folder(folder.0.clone());
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(store.file(), "{ not json").unwrap();

        assert_eq!(store.games("CONSOLE1"), []);
        store.save_games("CONSOLE1", &[game("AAA", "A")]).unwrap();
        assert_eq!(store.games("CONSOLE1"), [game("AAA", "A")]);
    }

    #[test]
    fn a_game_whose_product_id_could_leave_the_art_folder_is_dropped() {
        let folder = NewFolder::new("library-odd-id");
        let store = LibraryStore::in_folder(folder.0.clone());
        fs::create_dir_all(&folder.0).unwrap();
        let mut odd = game("../x", "Odd");
        odd.product_id = "../../x".to_owned();
        let text = serde_json::to_string(&serde_json::json!({
            "consoles": { "CONSOLE1": [odd, game("AAA", "A")] }
        }))
        .unwrap();
        fs::write(store.file(), text).unwrap();

        assert_eq!(store.games("CONSOLE1"), [game("AAA", "A")]);
        assert_eq!(store.art_path("../../x"), None);
        assert!(store.save_art("../../x", b"png").is_err());
    }

    #[test]
    fn clear_deletes_the_list_and_the_art() {
        let folder = NewFolder::new("library-clear");
        let store = LibraryStore::in_folder(folder.0.clone());
        store.clear().unwrap();
        store.save_games("CONSOLE1", &[game("AAA", "A")]).unwrap();
        store.save_art("AAA", b"png").unwrap();
        assert_eq!(fs::read(store.art_path("AAA").unwrap()).unwrap(), b"png");

        store.clear().unwrap();

        assert_eq!(store.games("CONSOLE1"), []);
        assert!(!store.file().exists());
        assert!(!store.art_folder().exists());
    }

    #[cfg(unix)]
    #[test]
    fn the_folders_and_files_are_the_users_alone() {
        use std::{os::unix::fs::PermissionsExt, path::Path};
        let folder = NewFolder::new("library-modes");
        let store = LibraryStore::in_folder(folder.0.clone());
        store.save_games("CONSOLE1", &[game("AAA", "A")]).unwrap();
        store.save_art("AAA", b"png").unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;

        assert_eq!(mode(&folder.0), 0o700);
        assert_eq!(mode(&store.file()), 0o600);
        assert_eq!(mode(&store.art_folder()), 0o700);
        assert_eq!(mode(&store.art_path("AAA").unwrap()), 0o600);
    }
}
