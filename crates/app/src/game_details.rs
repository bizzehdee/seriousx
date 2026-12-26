//! What the Game Pass catalogue says of a game that the library's filter
//! uses (#247): its genres, the consoles it plays on, and how it is played.
//! Kept in `game-details.json` in the client's state folder, by product ID,
//! for the installed games and the cloud's alike.
//!
//! The IDs say what the user plays: nothing of them is logged beyond a
//! failure's kind.

use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{game_catalog::GameCatalog, state_file};

/// The file's name, in the client's state folder.
pub(crate) const FILE_NAME: &str = "game-details.json";

/// A genre of the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Genre {
    ActionAdventure,
    CardBoard,
    Classics,
    FamilyKids,
    Fighting,
    Moba,
    Music,
    Platformer,
    PuzzleTrivia,
    RacingFlying,
    RolePlaying,
    Shooter,
    Simulation,
    Sports,
    Strategy,
    Tools,
    Other,
}

impl Genre {
    /// The genre that the catalogue calls `name`; none for one that the
    /// client does not know.
    pub(crate) fn from_catalog(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "action & adventure" => Self::ActionAdventure,
            "card & board" => Self::CardBoard,
            "classics" => Self::Classics,
            "family & kids" => Self::FamilyKids,
            "fighting" => Self::Fighting,
            "multi-player online battle arena" => Self::Moba,
            "music" => Self::Music,
            "platformer" => Self::Platformer,
            "puzzle & trivia" => Self::PuzzleTrivia,
            "racing & flying" => Self::RacingFlying,
            "role playing" => Self::RolePlaying,
            "shooter" => Self::Shooter,
            "simulation" => Self::Simulation,
            "sports" => Self::Sports,
            "strategy" => Self::Strategy,
            "tools" => Self::Tools,
            "other" => Self::Other,
            _ => return None,
        })
    }
}

/// A way to play a game, alone or with others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Players {
    Single,
    OnlineMultiplayer,
    LocalMultiplayer,
    OnlineCoop,
    LocalCoop,
    SplitScreen,
}

impl Players {
    /// Every value, in the order the filter lists them.
    pub(crate) const ALL: [Self; 6] = [
        Self::Single,
        Self::OnlineMultiplayer,
        Self::LocalMultiplayer,
        Self::OnlineCoop,
        Self::LocalCoop,
        Self::SplitScreen,
    ];

    /// The way to play that the catalogue's attribute `name` stands for.
    pub(crate) fn from_attribute(name: &str) -> Option<Self> {
        Some(match name {
            "SinglePlayer" => Self::Single,
            "XblOnlineMultiPlayer" => Self::OnlineMultiplayer,
            "XblLocalMultiPlayer" => Self::LocalMultiplayer,
            "XblOnlineCoop" => Self::OnlineCoop,
            "XblLocalCoop" => Self::LocalCoop,
            "SharedSplitScreen" => Self::SplitScreen,
            _ => return None,
        })
    }
}

/// What the catalogue says of one game; what it leaves out is empty.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GameDetails {
    #[serde(default)]
    pub(crate) genres: Vec<Genre>,
    #[serde(default)]
    pub(crate) players: Vec<Players>,
    /// Made to use the Xbox Series X and S.
    #[serde(default)]
    pub(crate) optimised: bool,
    /// Plays on an Xbox One, so not only on the Series X and S.
    #[serde(default)]
    pub(crate) xbox_one: bool,
    /// The title ID that Xbox Live knows it by (#249).
    #[serde(default)]
    pub(crate) title_id: Option<u32>,
}

/// What the file holds.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    /// By product ID, in capitals.
    games: BTreeMap<String, GameDetails>,
}

/// The details kept in one folder.
#[derive(Debug, Clone)]
pub(crate) struct DetailsStore {
    file: PathBuf,
}

impl DetailsStore {
    pub(crate) fn in_folder(folder: &Path) -> Self {
        Self {
            file: folder.join(FILE_NAME),
        }
    }

    /// The details kept, by product ID in capitals; none when there are
    /// none, or the file cannot be read.
    pub(crate) fn load(&self) -> HashMap<String, GameDetails> {
        state_file::load::<Kept>(&self.file)
            .games
            .into_iter()
            .collect()
    }

    /// Keeps `details`, by product ID, with those kept before. A failure is
    /// only logged.
    pub(crate) fn add(&self, details: impl IntoIterator<Item = (String, GameDetails)>) {
        let mut kept: Kept = state_file::load(&self.file);
        let before = kept.games.clone();
        kept.games.extend(
            details
                .into_iter()
                .map(|(id, details)| (id.to_ascii_uppercase(), details)),
        );
        if kept.games == before {
            return;
        }
        if let Err(error) = state_file::save(&self.file, &kept) {
            tracing::info!(kind = ?error.kind(), "the games' details could not be kept");
        }
    }

    /// Asks `catalog` for the details that `products`, store product IDs,
    /// lack, and keeps them. Details kept before they had a title ID count as
    /// lacking.
    pub(crate) async fn update(&self, catalog: &GameCatalog, products: &[&str]) {
        let known = self.load();
        let unknown: Vec<&str> = products
            .iter()
            .copied()
            .filter(|id| !is_known(&known, id))
            .collect();
        let games = catalog.games(&unknown).await;
        self.add(games.into_iter().map(|(id, game)| (id, game.details)));
    }
}

/// Whether `known` has all the details of the game `product_id`.
pub(crate) fn is_known(known: &HashMap<String, GameDetails>, product_id: &str) -> bool {
    known
        .get(&product_id.to_ascii_uppercase())
        .is_some_and(|details| details.title_id.is_some())
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::body_json};

    use super::*;
    use crate::state_file::tests::NewFolder;

    #[tokio::test]
    async fn the_details_are_asked_for_once_and_kept_in_capitals() {
        let server = MockServer::start().await;
        Mock::given(body_json(json!({ "Products": ["aaa1", "BBB2"] })))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "Products": {
                "AAA1": { "Categories": ["Shooter"], "AvailablePlatforms": ["XboxOne"], "XboxTitleId": "7" },
                "BBB2": { "XboxTitleId": 8 },
            } })),
            )
            .expect(1)
            .mount(&server)
            .await;
        let catalog = GameCatalog::new()
            .unwrap()
            .with_base_url(&server.uri())
            .unwrap();
        let folder = NewFolder::new("game-details");
        let store = DetailsStore::in_folder(&folder.0);
        // Kept before the title ID was.
        store.add([("BBB2".to_owned(), GameDetails::default())]);

        store.update(&catalog, &["aaa1", "BBB2"]).await;
        store.update(&catalog, &["AAA1", "BBB2"]).await;

        let shooter = GameDetails {
            genres: vec![Genre::Shooter],
            xbox_one: true,
            title_id: Some(7),
            ..GameDetails::default()
        };
        let named = GameDetails {
            title_id: Some(8),
            ..GameDetails::default()
        };
        assert_eq!(
            store.load(),
            HashMap::from([("AAA1".to_owned(), shooter), ("BBB2".to_owned(), named),])
        );
        let requests = server.received_requests().await.unwrap();
        assert!(!requests[0].headers.contains_key("authorization"));
    }

    #[test]
    fn a_broken_file_holds_no_details() {
        let folder = NewFolder::new("game-details-broken");
        std::fs::create_dir_all(&folder.0).unwrap();
        std::fs::write(folder.0.join(FILE_NAME), "{ not json").unwrap();
        assert_eq!(DetailsStore::in_folder(&folder.0).load(), HashMap::new());
    }
}
