//! The games that the account may play in the cloud (#236,
//! [record](../../../docs/decisions/cloud-gaming.md)): asked for, named, and
//! kept in `cloud-library.json` in the client's state folder.
//!
//! They say what the user may play: nothing of them is logged beyond their
//! number.

use std::{
    collections::HashMap,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use seriousx_auth::{AuthError, InvalidEndpoint};
use seriousx_signalling::{SignallingClient, SignallingError, is_product_id};

use crate::{
    cloud_art,
    game_catalog::{CatalogGame, GameCatalog},
    game_details::{self, DetailsStore},
    library::find_by,
    state_file, user_dirs,
};

/// The list's file name, in the client's state folder.
const FILE_NAME: &str = "cloud-library.json";
/// The line printed for an account without games to play.
const NO_GAMES: &str = "No cloud games for this account.";

/// A game that the account may play in the cloud.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudGame {
    /// The ID that a session is started by.
    pub title_id: String,
    /// The store's product ID.
    pub product_id: String,
    /// Its name in English, or its product ID when it has none.
    pub name: String,
    /// The path of its art on the image server, when the catalogue has any
    /// (#237).
    #[serde(default)]
    pub art: Option<String>,
}

/// A cloud game could not be chosen.
#[derive(Debug, thiserror::Error)]
pub enum CloudLibraryError {
    /// The list could not be had.
    #[error("the cloud games could not be listed")]
    List(#[from] SignallingError),
    /// No game has that name or product ID.
    #[error("no cloud game of this account has that name or product ID (see `seriousx cloud`)")]
    NoGame,
    /// Several games have that name.
    #[error("{0} cloud games have that name; give the product ID (see `seriousx cloud`)")]
    SeveralGames(usize),
}

/// What `cloud-library.json` holds.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    /// Last played first, and then by name.
    games: Vec<CloudGame>,
}

/// The catalogue and the file that the cloud's games come from.
pub struct CloudLibrary {
    catalog: GameCatalog,
    file: Option<PathBuf>,
}

impl CloudLibrary {
    /// The library of the production services, kept in the user's state
    /// folder when the system names one.
    pub fn new() -> Result<Self, AuthError> {
        Ok(Self {
            catalog: GameCatalog::new()?,
            file: file_in_state_folder(),
        })
    }

    /// Asks `base_url` for the names, for a test's local server.
    pub fn with_catalog_url(mut self, base_url: &str) -> Result<Self, InvalidEndpoint> {
        self.catalog = self.catalog.with_base_url(base_url)?;
        Ok(self)
    }

    /// Keeps the list in `folder` in place of the state folder.
    #[must_use]
    pub fn in_folder(mut self, folder: &Path) -> Self {
        self.file = Some(folder.join(FILE_NAME));
        self
    }

    /// The games kept; none when there are none, or the file cannot be
    /// read. Those with an ID that no path may hold are left out.
    pub fn kept(&self) -> Vec<CloudGame> {
        let Some(file) = &self.file else {
            return Vec::new();
        };
        let mut games = state_file::load::<Kept>(file).games;
        games.retain(|game| is_product_id(&game.product_id));
        games
    }

    /// Asks Xbox Cloud Gaming, through `cloud`, for the account's games,
    /// last played first and then by name, and keeps them. The catalogue is
    /// asked only for the games whose name, art or details are not kept yet.
    /// A list that cannot be kept is still given.
    pub async fn refresh(
        &self,
        cloud: &SignallingClient,
    ) -> Result<Vec<CloudGame>, CloudLibraryError> {
        let titles = cloud.cloud_titles().await?;
        let recent = cloud.recent_cloud_titles().await.unwrap_or_else(|error| {
            // Only the order needs it.
            tracing::info!(%error, "the cloud games played last are not known");
            Vec::new()
        });
        let details = self
            .file
            .as_deref()
            .and_then(Path::parent)
            .map(DetailsStore::in_folder);
        let detailed = details.as_ref().map(DetailsStore::load);
        let mut known: HashMap<String, CatalogGame> = self
            .kept()
            .into_iter()
            .filter(|game| game.name != game.product_id && game.art.is_some())
            .filter(|game| {
                let id = game.product_id.to_ascii_uppercase();
                detailed.as_ref().is_none_or(|kept| kept.contains_key(&id))
            })
            .map(|game| {
                let known = CatalogGame {
                    name: Some(game.name),
                    art: game.art,
                    ..CatalogGame::default()
                };
                (game.product_id, known)
            })
            .collect();
        let unknown: Vec<&str> = titles
            .iter()
            .map(|title| title.product_id.as_str())
            .filter(|id| !known.contains_key(*id))
            .collect();
        let asked = self.catalog.games(&unknown).await;
        if let Some(details) = details {
            details.add(
                asked
                    .iter()
                    .map(|(id, game)| (id.clone(), game.details.clone())),
            );
        }
        // Not asked for by all of them: a name kept before stays when the
        // catalogue does not answer.
        known.extend(asked);

        let mut games: Vec<CloudGame> = titles
            .into_iter()
            .map(|title| {
                let CatalogGame { name, art, .. } =
                    known.get(&title.product_id).cloned().unwrap_or_default();
                CloudGame {
                    name: name.unwrap_or_else(|| title.product_id.clone()),
                    art,
                    title_id: title.title_id,
                    product_id: title.product_id,
                }
            })
            .collect();
        games.sort_by_cached_key(|game| {
            let played = recent.iter().position(|id| *id == game.title_id);
            (played.unwrap_or(usize::MAX), game.name.to_lowercase())
        });
        let kept = Kept { games };
        if let Some(file) = &self.file
            && let Err(error) = state_file::save(file, &kept)
        {
            tracing::info!(kind = ?error.kind(), "the cloud games could not be kept");
        }
        Ok(kept.games)
    }
}

fn file_in_state_folder() -> Option<PathBuf> {
    user_dirs::user_state_dir(|name| std::env::var_os(name))
        .map(|dir| dir.join("seriousx").join(FILE_NAME))
}

/// Deletes the list, the art and the games' details kept in the user's state
/// folder: when the user clears the library, and when they sign out, as the
/// games are the account's. A failure is only logged.
pub(crate) fn clear_kept() {
    let Some(file) = file_in_state_folder() else {
        return;
    };
    let art = file.with_file_name(cloud_art::FOLDER);
    let details = file.with_file_name(game_details::FILE_NAME);
    let deleted = [
        state_file::delete(&file),
        state_file::delete_folder(&art),
        state_file::delete(&details),
    ];
    for error in deleted.into_iter().filter_map(Result::err) {
        tracing::warn!(kind = ?error.kind(), "the cloud games could not be cleared");
    }
}

/// The game among `games` whose product ID is `wanted`, else the one whose
/// name is `wanted`, ignoring case.
pub fn find_game<'a>(
    games: &'a [CloudGame],
    wanted: &str,
) -> Result<&'a CloudGame, CloudLibraryError> {
    find_by(games, wanted, |game| (&game.product_id, &game.name)).map_err(|found| match found {
        0 => CloudLibraryError::NoGame,
        several => CloudLibraryError::SeveralGames(several),
    })
}

/// Prints the name of each of `games`, one a line, or that there are none.
/// The product ID follows a name that several games have, as only it finds
/// one of them.
pub fn write_games(games: &[CloudGame], out: &mut impl Write) -> io::Result<()> {
    if games.is_empty() {
        writeln!(out, "{NO_GAMES}")?;
    }
    for game in games {
        if find_game(games, &game.name).is_ok() {
            writeln!(out, "{}", game.name)?;
        } else {
            writeln!(out, "{} ({})", game.name, game.product_id)?;
        }
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state_file::tests::NewFolder;

    fn game(product_id: &str, name: &str) -> CloudGame {
        CloudGame {
            title_id: format!("T{product_id}"),
            product_id: product_id.to_owned(),
            name: name.to_owned(),
            art: None,
        }
    }

    #[test]
    fn a_game_is_found_by_product_id_then_by_name_ignoring_case() {
        let games = [
            game("AAA1", "Contoso Racing"),
            game("BBB2", "Quest"),
            game("CCC3", "quest"),
        ];

        assert_eq!(find_game(&games, "bbb2").unwrap(), &games[1]);
        assert_eq!(find_game(&games, " CONTOSO racing").unwrap(), &games[0]);
        assert!(matches!(
            find_game(&games, "QUEST"),
            Err(CloudLibraryError::SeveralGames(2))
        ));
        assert!(matches!(
            find_game(&games, "Nothing"),
            Err(CloudLibraryError::NoGame)
        ));
    }

    #[test]
    fn the_names_are_printed_or_that_there_are_none() {
        let printed = |games: &[CloudGame]| {
            let mut out = Vec::new();
            write_games(games, &mut out).unwrap();
            String::from_utf8(out).unwrap()
        };
        assert_eq!(
            printed(&[game("AAA1", "Contoso Racing"), game("BBB2", "Quest")]),
            "Contoso Racing\nQuest\n"
        );
        assert_eq!(
            printed(&[game("AAA1", "Quest"), game("BBB2", "quest")]),
            "Quest (AAA1)\nquest (BBB2)\n"
        );
        assert_eq!(printed(&[]), "No cloud games for this account.\n");
    }

    #[test]
    fn a_broken_file_and_a_bad_product_id_give_no_games() {
        let folder = NewFolder::new("cloud-broken");
        let library = CloudLibrary::new().unwrap().in_folder(&folder.0);
        assert_eq!(library.kept(), []);
        let file = folder.0.join(FILE_NAME);
        let kept = Kept {
            games: vec![game("../x", "Odd"), game("AAA1", "A")],
        };
        state_file::save(&file, &kept).unwrap();
        assert_eq!(library.kept(), [game("AAA1", "A")]);
        std::fs::write(&file, "{ not json").unwrap();
        assert_eq!(library.kept(), []);
    }
}
