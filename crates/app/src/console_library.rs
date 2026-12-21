//! The games installed on a console, and launching one, through Xbox
//! Live's console command service (#212,
//! [record](../../../docs/decisions/library.md)).
//!
//! The list says what the user plays: nothing of it is logged.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use seriousx_auth::XboxToken;

use crate::{
    console_command::{CommandError, ConsoleCommands},
    title_hub,
};

/// The console command service's list of installed titles.
const INSTALLED_LIST: &str = "installedApps";
/// The `contentType` of a game, as against an app or an add-on.
const GAME_CONTENT: &str = "Game";
/// The longest product ID kept, in characters.
const MAX_PRODUCT_ID_CHARS: usize = 32;
/// The longest package family name kept, in characters.
const MAX_PACKAGE_CHARS: usize = 128;

/// A game installed on a console.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Game {
    /// The store's product ID, which launches it.
    pub(crate) product_id: String,
    /// Its title ID.
    pub(crate) title_id: u32,
    /// Its name, as the console lists it.
    pub(crate) name: String,
    /// When it last ran, as the service writes it (UTC, ISO 8601).
    pub(crate) last_played: Option<String>,
    /// Its package family name, which finds its art; none for some titles.
    pub(crate) package: Option<String>,
}

/// The list's answer: entries are read one by one, so one that cannot be
/// read is left out and the rest are kept.
#[derive(Deserialize)]
struct Installed {
    #[serde(default)]
    result: Option<Vec<Value>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    one_store_product_id: Option<String>,
    title_id: Option<u32>,
    aumid: Option<String>,
    last_active_time: Option<String>,
    /// Absent from the answers seen (#222); the kind is in `content_type`.
    #[serde(default)]
    is_game: bool,
    content_type: Option<String>,
    name: Option<String>,
}

impl Entry {
    /// Whether the entry is a game: its `contentType` says so, or, in the
    /// sources' model, its `isGame`.
    fn is_game(&self) -> bool {
        self.is_game || self.content_type.as_deref() == Some(GAME_CONTENT)
    }
}

impl CommandError {
    /// The line shown when a game was not launched for this reason.
    pub(crate) fn launch_line(self) -> &'static str {
        match self {
            Self::RemoteOff => {
                "The game did not start: the console's remote features are off. Turn them on in its settings, under Devices & connections, Remote features."
            }
            Self::NotFound => {
                "The game did not start: Xbox Live does not know the console as one of the account's consoles."
            }
            Self::NotPaired => {
                "The game did not start: the console is not paired with the account."
            }
            Self::Refused => "The game did not start: Xbox Live refused the request.",
            Self::Unreachable => "The game did not start: Xbox Live could not be reached.",
            Self::NoToken => "The game did not start: the sign-in could not be used.",
        }
    }

    /// The line shown when the library was not updated for this reason.
    pub(crate) fn library_line(self) -> &'static str {
        match self {
            Self::RemoteOff => {
                "The library was not updated: the console's remote features are off. Turn them on in its settings, under Devices & connections, Remote features."
            }
            Self::NotFound => {
                "The library was not updated: Xbox Live does not know the console as one of the account's consoles."
            }
            Self::NotPaired => {
                "The library was not updated: the console is not paired with the account."
            }
            Self::Refused => "The library was not updated: Xbox Live refused the request.",
            Self::Unreachable => "The library was not updated: Xbox Live could not be reached.",
            Self::NoToken => "The library was not updated: the sign-in could not be used.",
        }
    }
}

/// The games installed on the console `server_id`, last played first.
pub(crate) async fn installed_games(
    commands: &ConsoleCommands,
    token: &XboxToken,
    server_id: &str,
) -> Result<Vec<Game>, CommandError> {
    let installed: Installed = commands.list(token, server_id, INSTALLED_LIST).await?;
    Ok(games_of(installed.result.unwrap_or_default()))
}

/// Asks the console `server_id` to start the game `product_id`.
pub(crate) async fn launch(
    commands: &ConsoleCommands,
    token: &XboxToken,
    server_id: &str,
    product_id: &str,
) -> Result<(), CommandError> {
    if !is_product_id(product_id) {
        return Err(CommandError::Refused);
    }
    commands
        .send(
            token,
            server_id,
            "Shell",
            "ActivateApplicationWithOneStoreProductId",
            json!([{ "oneStoreProductId": product_id }]),
        )
        .await
}

/// The games among `entries`, last played first; titles that are not
/// games, or have no usable product ID or name, are left out.
fn games_of(entries: Vec<Value>) -> Vec<Game> {
    let mut games: Vec<Game> = entries
        .into_iter()
        .filter_map(|entry| serde_json::from_value::<Entry>(entry).ok())
        .filter(Entry::is_game)
        .filter_map(|entry| {
            let product_id = entry.one_store_product_id.filter(|id| is_product_id(id))?;
            Some(Game {
                product_id,
                title_id: entry.title_id?,
                name: title_hub::clean_name(&entry.name?)?,
                last_played: entry
                    .last_active_time
                    .filter(|time| time_key(time).is_some()),
                package: entry.aumid.as_deref().and_then(package_of),
            })
        })
        .collect();
    // Stable: titles never played keep the service's order, last.
    games.sort_by(|a, b| last_played_key(b).cmp(&last_played_key(a)));
    games
}

/// The order key of when `game` last ran; none sorts first, so last when
/// sorting newest first.
fn last_played_key(game: &Game) -> Option<(&str, u32)> {
    game.last_played.as_deref().and_then(time_key)
}

/// Whether `id` is 1 to 32 ASCII letters and digits, as product IDs are.
pub(crate) fn is_product_id(id: &str) -> bool {
    (1..=MAX_PRODUCT_ID_CHARS).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The package family name in the application ID `aumid`: what comes
/// before `!`, when it is letters, digits, `.`, `_` and `-`.
fn package_of(aumid: &str) -> Option<String> {
    let (package, _) = aumid.split_once('!')?;
    let usable = (1..=MAX_PACKAGE_CHARS).contains(&package.len())
        && package
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    usable.then(|| package.to_owned())
}

/// A key that orders the service's times, `2020-10-07T21:00:48.036Z`
/// (the fraction optional), in time; none for any other text.
fn time_key(time: &str) -> Option<(&str, u32)> {
    let time = time.strip_suffix('Z')?;
    let (whole, fraction) = match time.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (time, None),
    };
    let shape = b"0000-00-00T00:00:00";
    let fits = whole.len() == shape.len()
        && whole.bytes().zip(shape).all(|(b, s)| match s {
            b'0' => b.is_ascii_digit(),
            _ => b == *s,
        });
    if !fits {
        return None;
    }
    let nanos = match fraction {
        None => 0,
        Some(digits)
            if (1..=9).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) =>
        {
            format!("{digits:0<9}").parse().ok()?
        }
        Some(_) => return None,
    };
    Some((whole, nanos))
}

#[cfg(test)]
mod tests {
    use wiremock::{
        Mock, MockServer, Request, ResponseTemplate,
        matchers::{method, path, query_param},
    };

    use super::*;
    use crate::console_command::tests::{SERVER_ID, commands, token};

    fn entry(product: &str, name: &str, last: Option<&str>, is_game: bool) -> Value {
        json!({
            "oneStoreProductId": product,
            "titleId": 12206284,
            "aumid": format!("Contoso.{product}_8wekyb3d8bbwe!App"),
            "lastActiveTime": last,
            "isGame": is_game,
            "name": name,
            "contentType": if is_game { "Game" } else { "App" },
            "instanceId": "x",
            "storageDeviceId": "y",
            "uniqueId": "z",
            "version": 1.0,
            "sizeInBytes": 2.0,
            "installTime": "2019-12-15T22:51:36.464Z",
        })
    }

    #[test]
    fn only_games_with_a_product_id_and_a_name_are_kept_last_played_first() {
        let games = games_of(vec![
            entry("OLDGAME00001", "Old", Some("2020-01-01T00:00:00Z"), true),
            entry("NEVERPLAYED1", "Never", None, true),
            entry(
                "NETFLIX00001",
                "Netflix",
                Some("2024-01-01T00:00:00Z"),
                false,
            ),
            entry("NEWGAME00001", "New", Some("2024-06-01T10:00:00.5Z"), true),
            entry(
                "SAMESECOND01",
                "Same second, earlier",
                Some("2024-06-01T10:00:00.25Z"),
                true,
            ),
            entry("bad id!", "Bad ID", None, true),
            entry("NONAME000001", " \u{7} ", None, true),
            json!({ "titleId": "not a number", "isGame": true }),
            entry("NEVERPLAYED2", "Never too", Some("yesterday"), true),
        ]);

        let names: Vec<_> = games.iter().map(|game| game.name.as_str()).collect();
        assert_eq!(
            names,
            ["New", "Same second, earlier", "Old", "Never", "Never too"]
        );
        assert_eq!(games[0].product_id, "NEWGAME00001");
        assert_eq!(games[0].title_id, 12206284);
        assert_eq!(
            games[0].package.as_deref(),
            Some("Contoso.NEWGAME00001_8wekyb3d8bbwe")
        );
        assert_eq!(games[4].last_played, None);
    }

    /// An entry as the service gave it in December 2026 (#222): no
    /// `isGame`, the kind in `contentType`, and add-ons without a title ID.
    fn observed_entry(product: &str, name: &str, content_type: &str) -> Value {
        let mut entry = json!({
            "oneStoreProductId": product,
            "name": name,
            "contentType": content_type,
            "installTime": "2019-12-15T22:51:36.464Z",
            "storageDeviceId": "y",
            "uniqueId": "z",
            "version": 1.0,
            "sizeInBytes": 2.0,
        });
        if content_type == "Dlc" {
            entry["parentId"] = json!("p");
        } else {
            entry["titleId"] = json!(12206284);
            entry["aumid"] = json!(format!("Contoso.{product}_8wekyb3d8bbwe!App"));
            entry["lastActiveTime"] = json!("2024-01-01T00:00:00Z");
        }
        entry
    }

    #[test]
    fn games_are_the_entries_whose_content_type_is_game() {
        let games = games_of(vec![
            observed_entry("GAME00000001", "A game", "Game"),
            observed_entry("APP000000001", "An app", "App"),
            observed_entry("DLC000000001", "An add-on", "Dlc"),
        ]);

        let names: Vec<_> = games.iter().map(|game| game.name.as_str()).collect();
        assert_eq!(names, ["A game"]);
    }

    #[test]
    fn a_package_comes_from_an_application_id_with_usable_characters() {
        assert_eq!(package_of("A.B_c-1!App").as_deref(), Some("A.B_c-1"));
        assert_eq!(package_of("NoBang"), None);
        assert_eq!(package_of("bad/path!App"), None);
        assert_eq!(package_of("!App"), None);
    }

    #[test]
    fn product_ids_are_letters_and_digits() {
        assert!(is_product_id("C2DCVRMJ9V45"));
        assert!(!is_product_id(""));
        assert!(!is_product_id("C2DC VRMJ"));
        assert!(!is_product_id(&"A".repeat(33)));
    }

    #[tokio::test]
    async fn the_installed_list_is_asked_for_the_console() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/lists/installedApps"))
            .and(query_param("deviceId", SERVER_ID))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": { "errorCode": "OK", "errorMessage": null },
                "result": [entry("C2DCVRMJ9V45", "A game", None, true)],
                "agentUserId": null,
            })))
            .expect(1)
            .mount(&server)
            .await;

        let games = installed_games(&commands(&server), &token(), SERVER_ID)
            .await
            .unwrap();

        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "A game");
    }

    #[tokio::test]
    async fn a_launch_is_the_shell_command_with_the_product_id() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/commands"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": { "errorCode": "OK", "errorMessage": null },
                "opId": "op",
            })))
            .expect(1)
            .mount(&server)
            .await;

        let outcome = launch(&commands(&server), &token(), SERVER_ID, "C2DCVRMJ9V45").await;

        assert_eq!(outcome, Ok(()));
        let requests: Vec<Request> = server.received_requests().await.unwrap();
        let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(body["type"], "Shell");
        assert_eq!(body["command"], "ActivateApplicationWithOneStoreProductId");
        assert_eq!(
            body["parameters"],
            json!([{ "oneStoreProductId": "C2DCVRMJ9V45" }])
        );
        assert_eq!(body["linkedXboxId"], SERVER_ID);
    }

    #[tokio::test]
    async fn a_launch_with_an_unusable_product_id_is_not_sent() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(500))
            .expect(0)
            .mount(&server)
            .await;

        let outcome = launch(&commands(&server), &token(), SERVER_ID, "a/b").await;

        assert_eq!(outcome, Err(CommandError::Refused));
    }

    #[tokio::test]
    async fn a_refused_launch_gives_its_reason() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": { "errorCode": "XboxNotPaired", "errorMessage": null },
            })))
            .mount(&server)
            .await;

        let outcome = launch(&commands(&server), &token(), SERVER_ID, "C2DCVRMJ9V45").await;

        assert_eq!(outcome, Err(CommandError::NotPaired));
        assert_eq!(
            CommandError::NotPaired.launch_line(),
            "The game did not start: the console is not paired with the account."
        );
    }

    #[tokio::test]
    async fn a_refused_list_gives_its_reason() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": { "errorCode": "XboxDataNotFound", "errorMessage": null },
                "result": null,
            })))
            .mount(&server)
            .await;

        let outcome = installed_games(&commands(&server), &token(), SERVER_ID).await;

        assert_eq!(outcome, Err(CommandError::NotFound));
        assert_eq!(
            CommandError::NotFound.library_line(),
            "The library was not updated: Xbox Live does not know the console as one of the account's consoles."
        );
    }
}
