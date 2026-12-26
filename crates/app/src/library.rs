//! The library (#212, [record](../../../docs/decisions/library.md)): a
//! console's games from Xbox Live, kept with their art in the state
//! folder, and the launch of one. The command line, the main window and
//! the stream bar use it.

use std::io::{self, Write};

use seriousx_auth::{AuthError, TokenManager, XboxToken};
use seriousx_signalling::is_product_id;

use crate::{
    cloud_library,
    console_command::{CommandError, ConsoleCommands},
    console_drives::{self, Drive},
    console_install::{self, Download},
    console_library::{self, Game},
    console_uninstall::{self, UninstallError},
    game_art::{self, GameArt},
    game_catalog::GameCatalog,
    library_store::LibraryStore,
    owned_library,
    store_catalog::StoreCatalog,
    title_hub::TitleHub,
};

/// The line printed for a console with no games.
const NO_GAMES: &str = "The console lists no games.";

/// A game could not be chosen from the console's list.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LibraryError {
    /// The list could not be had.
    #[error("the console's games could not be listed: {0}")]
    List(CommandError),
    /// No game has that name or product ID.
    #[error("the console lists no game with that name or product ID (see `seriousx library`)")]
    NoGame,
    /// Several games have that name.
    #[error(
        "{0} of the console's games have that name; give the product ID (see `seriousx library`)"
    )]
    SeveralGames(usize),
}

/// The clients and the store that the library uses.
pub(crate) struct Library {
    commands: ConsoleCommands,
    title_hub: TitleHub,
    catalog: StoreCatalog,
    art: GameArt,
    details: GameCatalog,
    store: Option<LibraryStore>,
}

impl Library {
    /// The library of the production services, kept in the user's state
    /// folder when the system names one.
    pub(crate) fn new() -> Result<Self, AuthError> {
        Ok(Self {
            commands: ConsoleCommands::new()?,
            title_hub: TitleHub::new()?,
            catalog: StoreCatalog::new()?,
            art: GameArt::new()?,
            details: GameCatalog::new()?,
            store: LibraryStore::in_state_folder(),
        })
    }

    /// Asks Xbox Live for the games of the console `server_id`, and keeps
    /// them. A list that cannot be kept is still given.
    pub(crate) async fn refresh(
        &self,
        token: &XboxToken,
        server_id: &str,
    ) -> Result<Vec<Game>, CommandError> {
        let games = console_library::installed_games(&self.commands, token, server_id).await?;
        if let Some(store) = &self.store
            && let Err(error) = store.save_games(server_id, &games)
        {
            tracing::info!(kind = ?error.kind(), "the library could not be kept");
        }
        Ok(games)
    }

    /// The drives of the console `server_id` (#255); none when they cannot
    /// be had.
    pub(crate) async fn drives(&self, token: &XboxToken, server_id: &str) -> Vec<Drive> {
        console_drives::drives(&self.commands, token, server_id)
            .await
            .unwrap_or_else(|error| {
                tracing::info!(%error, "the console's drives could not be listed");
                Vec::new()
            })
    }

    /// Fetches and keeps the art that `games` lack; gives how many
    /// pictures were kept.
    pub(crate) async fn update_art(&self, token: &XboxToken, games: &[Game]) -> usize {
        match &self.store {
            Some(store) => {
                game_art::update_art(
                    store,
                    &self.title_hub,
                    &self.catalog,
                    &self.art,
                    token,
                    games,
                )
                .await
            }
            None => 0,
        }
    }

    /// Asks for and keeps the details that `games` lack, for the filter
    /// (#247).
    pub(crate) async fn update_details(&self, games: &[Game]) {
        if let Some(store) = &self.store {
            let products: Vec<&str> = games.iter().map(|game| game.product_id.as_str()).collect();
            store.details().update(&self.details, &products).await;
        }
    }

    /// Asks the console `server_id` to install the game `product_id` (#252).
    pub(crate) async fn install(
        &self,
        token: &XboxToken,
        server_id: &str,
        product_id: &str,
    ) -> Result<(), CommandError> {
        console_install::install(&self.commands, token, server_id, product_id).await
    }

    /// Uninstalls the game `product_id` from the console `server_id` (#253).
    pub(crate) async fn uninstall(
        &self,
        token: &XboxToken,
        server_id: &str,
        product_id: &str,
    ) -> Result<(), UninstallError> {
        console_uninstall::uninstall(&self.commands, token, server_id, product_id).await
    }

    /// The downloads of the console `server_id` (#252).
    pub(crate) async fn downloads(
        &self,
        token: &XboxToken,
        server_id: &str,
    ) -> Result<Vec<Download>, CommandError> {
        console_install::downloads(&self.commands, token, server_id).await
    }

    /// Asks the console `server_id` to start the game `product_id`.
    pub(crate) async fn launch(
        &self,
        token: &XboxToken,
        server_id: &str,
        product_id: &str,
    ) -> Result<(), CommandError> {
        console_library::launch(&self.commands, token, server_id, product_id).await
    }
}

/// Deletes the games that are the account's, the cloud's and those owned.
fn clear_account_games() {
    cloud_library::clear_kept();
    owned_library::clear_kept();
}

/// Deletes the games that are the account's, and the user's marks on games,
/// when the user signs out.
pub(crate) fn clear_account() {
    clear_account_games();
    if let Some(store) = LibraryStore::in_state_folder()
        && let Err(error) = store.delete_marks()
    {
        tracing::warn!(kind = ?error.kind(), "the marks on the games could not be deleted");
    }
}

/// Deletes the games, the cloud's and those owned too, and the art kept in the user's state
/// folder; a failure is only logged. The user's marks stay, as they cannot
/// be asked for again (#256).
pub(crate) fn clear_kept() {
    clear_account_games();
    let Some(store) = LibraryStore::in_state_folder() else {
        return;
    };
    match store.clear() {
        Ok(()) => tracing::info!("the library was cleared"),
        Err(error) => tracing::warn!(kind = ?error.kind(), "the library could not be cleared"),
    }
}

/// The web token for the library's requests.
pub(crate) async fn token(manager: &TokenManager) -> Result<XboxToken, CommandError> {
    manager.web_token().await.map_err(|error| {
        tracing::info!(%error, "no token for the library");
        CommandError::NoToken
    })
}

/// The game among `games` whose product ID is `wanted`, else the one whose
/// name is `wanted`, ignoring case.
pub(crate) fn find_game<'a>(games: &'a [Game], wanted: &str) -> Result<&'a Game, LibraryError> {
    find_by(games, wanted, |game| (&game.product_id, &game.name)).map_err(|found| match found {
        0 => LibraryError::NoGame,
        several => LibraryError::SeveralGames(several),
    })
}

/// The game among `games`, each with the product ID and the name that `ids`
/// gives, whose product ID is `wanted`, else the one whose name is
/// `wanted`, ignoring case. Otherwise how many have that name.
pub(crate) fn find_by<'a, G>(
    games: &'a [G],
    wanted: &str,
    ids: impl Fn(&G) -> (&str, &str),
) -> Result<&'a G, usize> {
    let wanted = wanted.trim();
    if is_product_id(wanted)
        && let Some(game) = games
            .iter()
            .find(|game| ids(game).0.eq_ignore_ascii_case(wanted))
    {
        return Ok(game);
    }
    let named: Vec<&G> = games
        .iter()
        .filter(|game| ids(game).1.to_lowercase() == wanted.to_lowercase())
        .collect();
    match named.as_slice() {
        [game] => Ok(game),
        found => Err(found.len()),
    }
}

/// Prints `games`, one a line with its product ID, or that there are none.
pub(crate) fn write_games(games: &[Game], out: &mut impl Write) -> io::Result<()> {
    if games.is_empty() {
        writeln!(out, "{NO_GAMES}")?;
    }
    for game in games {
        writeln!(out, "{} ({})", game.name, game.product_id)?;
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_game_is_found_by_product_id_then_by_name_ignoring_case() {
        let games = [
            game("AAA111", "Contoso Racing"),
            game("BBB222", "Fabrikam Quest"),
            game("CCC333", "fabrikam quest"),
            game("DDD444", "AAA111"),
        ];

        assert_eq!(find_game(&games, "aaa111").unwrap().product_id, "AAA111");
        assert_eq!(
            find_game(&games, " contoso RACING ").unwrap().product_id,
            "AAA111"
        );
        assert_eq!(
            find_game(&games, "Fabrikam Quest").unwrap_err(),
            LibraryError::SeveralGames(2)
        );
        assert_eq!(find_game(&games, "BBB222").unwrap().name, "Fabrikam Quest");
        assert_eq!(
            find_game(&games, "Nothing").unwrap_err(),
            LibraryError::NoGame
        );
    }

    #[test]
    fn the_games_are_printed_with_their_product_ids_or_none() {
        let mut out = Vec::new();
        write_games(
            &[game("AAA111", "Contoso Racing"), game("BBB222", "Quest")],
            &mut out,
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "Contoso Racing (AAA111)\nQuest (BBB222)\n"
        );

        let mut out = Vec::new();
        write_games(&[], &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "The console lists no games.\n"
        );
    }

    #[test]
    fn a_list_error_names_its_reason() {
        assert_eq!(
            LibraryError::List(CommandError::RemoteOff).to_string(),
            "the console's games could not be listed: the console's remote features are off; turn them on in its settings, under Devices & connections, Remote features"
        );
    }
}
