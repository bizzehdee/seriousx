//! The library kept on disk (#212,
//! [record](../../../docs/decisions/library.md)): the games of each
//! console, in `library.json`, and their art, in `art/`, both in the
//! client's state folder, so the grid shows at once. "Clear library"
//! deletes both.
//!
//! They say what the user plays: the folder is the user's alone on Unix,
//! and nothing of them is logged beyond a failure's kind.

use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;

use serde::{Deserialize, Serialize};

use crate::{
    console_library::{Game, is_product_id},
    user_dirs, window_mode,
};

/// The list's file name, in the client's state folder.
const FILE_NAME: &str = "library.json";
/// The art's folder name, in the client's state folder.
const ART_FOLDER: &str = "art";
/// The mode of a file that only the user can read, where the system has
/// modes.
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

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
        user_dirs::user_state_dir(|name| std::env::var_os(name))
            .map(|dir| Self::in_folder(dir.join("seriousx")))
    }

    /// The library in `folder`.
    pub(crate) fn in_folder(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// The games kept for the console `server_id`; none when there are
    /// none, or the file cannot be read.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the main window uses it from #212's unit 6")
    )]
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
        write_private(&path, png)
    }

    /// Deletes the list and the art. Nothing to delete is not an error.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the main window uses it from #212's unit 6")
    )]
    pub(crate) fn clear(&self) -> io::Result<()> {
        let missing_is_fine = |result: io::Result<()>| match result {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        };
        missing_is_fine(fs::remove_file(self.file()))?;
        missing_is_fine(fs::remove_dir_all(self.art_folder()))
    }

    fn file(&self) -> PathBuf {
        self.folder.join(FILE_NAME)
    }

    /// The library on disk: empty when there is none, and, with a note in
    /// the log, when the file cannot be read or parsed. Games whose
    /// product ID is not letters and digits are left out.
    fn load(&self) -> Library {
        let mut library = match fs::read(self.file()) {
            Ok(bytes) => serde_json::from_slice::<Library>(&bytes).unwrap_or_else(|_| {
                tracing::info!("the library file could not be parsed; it counts as empty");
                Library::default()
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Library::default(),
            Err(error) => {
                tracing::info!(kind = ?error.kind(), "the library file could not be read");
                Library::default()
            }
        };
        for games in library.consoles.values_mut() {
            games.retain(|game| is_product_id(&game.product_id));
        }
        library
    }

    /// Writes `library` through a file beside it, renamed over it.
    fn save(&self, library: &Library) -> io::Result<()> {
        window_mode::folder_builder().create(&self.folder)?;
        let body = serde_json::to_vec(library).map_err(io::Error::other)?;
        let temporary = self.file().with_extension("json.new");
        let _ = fs::remove_file(&temporary);
        write_private(&temporary, &body)?;
        fs::rename(&temporary, self.file())
    }
}

/// Writes `body` to `path`, replacing it, as a file only the user can read
/// where the system has modes.
fn write_private(path: &Path, body: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(FILE_MODE);
    options.open(path)?.write_all(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder in the temporary folder of the system that does not exist,
    /// removed when this is dropped.
    struct NewFolder(PathBuf);

    impl NewFolder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("seriousx-library-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for NewFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn game(product_id: &str, name: &str) -> Game {
        Game {
            product_id: product_id.to_owned(),
            title_id: 1,
            name: name.to_owned(),
            last_played: Some("2024-06-01T10:00:00Z".to_owned()),
            package: Some("Contoso.Game_8wekyb3d8bbwe".to_owned()),
        }
    }

    #[test]
    fn games_are_kept_for_each_console_and_no_temporary_file_is_left() {
        let folder = NewFolder::new("round-trip");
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
        let folder = NewFolder::new("broken");
        let store = LibraryStore::in_folder(folder.0.clone());
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(store.file(), "{ not json").unwrap();

        assert_eq!(store.games("CONSOLE1"), []);
        store.save_games("CONSOLE1", &[game("AAA", "A")]).unwrap();
        assert_eq!(store.games("CONSOLE1"), [game("AAA", "A")]);
    }

    #[test]
    fn a_game_whose_product_id_could_leave_the_art_folder_is_dropped() {
        let folder = NewFolder::new("odd-id");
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
        let folder = NewFolder::new("clear");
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
        use std::os::unix::fs::PermissionsExt;
        let folder = NewFolder::new("modes");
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
