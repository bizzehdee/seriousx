//! The user's friends on Xbox Live, and who is online (#250,
//! [record](../../../docs/decisions/friends.md)).
//!
//! The list is other people's personal data: only what the tab shows is
//! read, it is held in memory only, and nothing of it is logged.

use serde::Deserialize;
use serde_json::Value;
use seriousx_auth::{Service, XboxToken};

use crate::{
    game_progress, library_filter,
    remote_pictures::PictureName,
    title_hub,
    xbox_api::{ApiError, Target, XboxApi},
};

const PATH: &str = "/users/me/people/friends/decoration/presencedetail";
/// The contract of friends who are so both ways.
const CONTRACT: &str = "7";
/// The largest answer read: a thousand friends, the most an account has, at
/// about 3 KB each.
const LIMIT: usize = 4 * 1024 * 1024;

/// A friend, as the tab shows one.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Friend {
    pub(crate) gamertag: String,
    pub(crate) picture: Option<PictureName>,
    pub(crate) online: bool,
    /// What Xbox Live says that the friend does, or did last.
    pub(crate) doing: Option<String>,
    /// The title ID of the game that the friend plays now (#262).
    pub(crate) game: Option<u32>,
    /// The day the friend was last seen, as `2026-12-26`.
    pub(crate) last_seen: Option<String>,
}

/// A friend is not shown, so that none reaches the log.
impl std::fmt::Debug for Friend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Friend")
    }
}

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    people: Vec<Person>,
}

// Real names, places and biographies come too, and are not read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    gamertag: Option<String>,
    modern_gamertag: Option<String>,
    modern_gamertag_suffix: Option<String>,
    display_pic_raw: Option<String>,
    presence_state: Option<String>,
    presence_text: Option<String>,
    presence_details: Option<Vec<Presence>>,
    last_seen_date_time_utc: Option<String>,
}

/// What a person does on one device.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Presence {
    state: Option<String>,
    /// A number, or its digits.
    title_id: Option<Value>,
    #[serde(default)]
    is_game: bool,
    #[serde(default)]
    is_primary: bool,
}

impl Presence {
    /// The title ID, when it is a game that is played now.
    fn game(&self) -> Option<u32> {
        let away = |state: &str| !state.eq_ignore_ascii_case("Active");
        if !self.is_game || self.state.as_deref().is_some_and(away) {
            return None;
        }
        let id = match self.title_id.as_ref()? {
            Value::String(digits) => digits.parse().ok(),
            number => number.as_u64().and_then(|id| u32::try_from(id).ok()),
        };
        id.filter(|id| *id != 0)
    }
}

impl Person {
    /// None for one without a name.
    fn friend(self) -> Option<Friend> {
        let clean = |text: Option<String>| title_hub::clean_name(&text?);
        let modern = clean(self.modern_gamertag).map(|name| {
            match clean(self.modern_gamertag_suffix) {
                // As Xbox writes one that several people have.
                Some(suffix) => format!("{name}#{suffix}"),
                None => name,
            }
        });
        let state = self.presence_state.as_deref().unwrap_or("Offline");
        let online = !state.eq_ignore_ascii_case("Offline");
        let mut devices = self.presence_details.unwrap_or_default();
        // What the text tells of comes first.
        devices.sort_by_key(|device| !device.is_primary);
        Some(Friend {
            gamertag: modern.or_else(|| clean(self.gamertag))?,
            picture: self.display_pic_raw.as_deref().and_then(PictureName::of),
            online,
            game: devices.iter().find_map(Presence::game).filter(|_| online),
            doing: clean(self.presence_text),
            last_seen: game_progress::day(self.last_seen_date_time_utc.as_deref()),
        })
    }
}

/// Asks for the friends of the user of `token`, those online first and then
/// by name, with texts in `language`.
pub(crate) async fn ask(
    api: &XboxApi,
    token: &XboxToken,
    language: &str,
) -> Result<Vec<Friend>, ApiError> {
    let target = Target {
        service: Service::XboxPeopleHub,
        contract: CONTRACT,
        path: PATH,
        query: &[],
        limit: LIMIT,
    };
    let answer: Answer = api.get(token, language, &target).await?;
    let mut friends: Vec<Friend> = answer
        .people
        .into_iter()
        .filter_map(Person::friend)
        .collect();
    friends.sort_by_cached_key(|friend| {
        (
            !friend.online,
            library_filter::sort_key(&friend.gamertag),
            friend.gamertag.clone(),
        )
    });
    Ok(friends)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path},
    };

    use super::*;
    use crate::xbox_api::tests::token;

    async fn asked(body: ResponseTemplate) -> Result<Vec<Friend>, ApiError> {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(PATH))
            .and(header("x-xbl-contract-version", "7"))
            .respond_with(body)
            .expect(1)
            .mount(&server)
            .await;
        let api = XboxApi::new()
            .unwrap()
            .with_base_url(&[Service::XboxPeopleHub], &server.uri());
        ask(&api, &token(), "en").await
    }

    #[tokio::test]
    async fn those_online_come_first_and_then_by_name() {
        let friends = asked(ResponseTemplate::new(200).set_body_json(json!({ "people": [
            {
                "gamertag": "zoe1", "modernGamertag": "zoe", "modernGamertagSuffix": "1234",
                "realName": "Not read", "presenceState": "Offline", "presenceText": "Offline",
                "lastSeenDateTimeUtc": "2026-12-20T10:00:00Z",
            },
            { "gamertag": "Bea", "presenceState": "Offline", "lastSeenDateTimeUtc": null },
            { "gamertag": null },
            {
                "gamertag": "Max", "modernGamertag": "Max", "modernGamertagSuffix": "",
                "displayPicRaw": "https://images-eds-ssl.xboxlive.com/image?url=x&mode=Padding",
                "presenceState": "Online", "presenceText": "Contoso\nRacing",
            },
        ] })))
        .await
        .unwrap();

        let shown: Vec<_> = friends
            .iter()
            .map(|one| {
                (
                    one.gamertag.as_str(),
                    one.online,
                    one.doing.as_deref(),
                    one.last_seen.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("Max", true, Some("ContosoRacing"), None),
                ("Bea", false, None, None),
                ("zoe#1234", false, Some("Offline"), Some("2026-12-20")),
            ]
        );
        assert!(friends[0].picture.is_some());
        assert_eq!(format!("{:?}", friends[0]), "Friend");
    }

    #[tokio::test]
    async fn the_game_is_the_one_played_now_and_never_an_app() {
        let device = |id: Value, game, state: &str, primary| {
            json!({
                "State": state, "Device": "Scarlett", "TitleId": id,
                "PresenceText": "Not read", "IsGame": game, "IsPrimary": primary,
            })
        };
        let person = |state: &str, details: Value| json!({ "gamertag": "Max", "presenceState": state, "presenceDetails": details });
        for (body, game) in [
            (
                person("Online", json!([device(json!("77"), true, "Active", true)])),
                Some(77),
            ),
            (
                person("Online", json!([device(json!(77), true, "Active", true)])),
                Some(77),
            ),
            (
                person("Online", json!([device(json!("5"), false, "Active", true)])),
                None,
            ),
            (
                person(
                    "Online",
                    json!([
                        device(json!("8"), true, "Active", false),
                        device(json!("9"), true, "Active", true),
                        device(json!("5"), false, "Active", false),
                    ]),
                ),
                Some(9),
            ),
            (
                person(
                    "Online",
                    json!([device(json!("8"), true, "Inactive", true)]),
                ),
                None,
            ),
            (
                person("Offline", json!([device(json!("8"), true, "Active", true)])),
                None,
            ),
            (
                person("Online", json!([device(json!("x"), true, "Active", true)])),
                None,
            ),
            (person("Online", json!([])), None),
            (person("Online", Value::Null), None),
        ] {
            let answer = ResponseTemplate::new(200).set_body_json(json!({ "people": [body] }));
            assert_eq!(asked(answer).await.unwrap()[0].game, game, "{body}");
        }
    }

    #[tokio::test]
    async fn no_friends_and_a_refusal_are_told_apart() {
        let none = ResponseTemplate::new(200).set_body_json(json!({ "people": [] }));
        assert_eq!(asked(none).await, Ok(Vec::new()));
        assert_eq!(
            asked(ResponseTemplate::new(403)).await,
            Err(ApiError::Refused)
        );
    }
}
