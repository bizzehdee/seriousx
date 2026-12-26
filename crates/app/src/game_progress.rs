//! What the user did in one game: when it was last played, for how long, and
//! its achievements (#249,
//! [record](../../../docs/decisions/game-details.md)). Held in memory only.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::json;
use seriousx_auth::{Service, XboxToken};

use crate::{
    remote_pictures::PictureName,
    title_hub,
    xbox_api::{ApiError, Target, USUAL_LIMIT, XboxApi},
};

/// The most achievements in one answer.
const PAGE: &str = "50";
/// The most answers read for one list: more than any game has.
const MAX_PAGES: usize = 20;
/// The longest description shown, in characters.
const MAX_DESCRIPTION: usize = 300;
/// The statistic that has the time played.
pub(crate) const MINUTES_PLAYED: &str = "MinutesPlayed";
/// The kinds of title that TitleHub gives for the games of an Xbox 360.
const XBOX_360: [&str; 2] = ["Xbox360Game", "XboxArcadeGame"];

/// What the user did in a game. What a service did not give is none.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct GameProgress {
    /// The day it was last played, as `2026-12-26`.
    pub(crate) last_played: Option<String>,
    pub(crate) minutes: Option<u64>,
    /// The gamerscore earned, and that of the whole game.
    pub(crate) score: Option<(u32, u32)>,
    /// Those unlocked first, last unlocked first. None when they could not
    /// be had.
    pub(crate) achievements: Option<Vec<Achievement>>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Achievement {
    /// None for a locked secret one, which gives nothing else away either.
    pub(crate) name: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) score: Option<u32>,
    pub(crate) state: AchievementState,
    pub(crate) icon: Option<PictureName>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum AchievementState {
    /// On this day, when it is known.
    Unlocked(Option<String>),
    /// This far, from 0 to 100, when it is known.
    Locked(Option<u8>),
}

/// The day of `time`, a point in time as the services write it; none for the
/// date that stands for never.
pub(crate) fn day(time: Option<&str>) -> Option<String> {
    let day = time?.get(..10)?;
    let shaped = day.bytes().enumerate().all(|(at, byte)| match at {
        4 | 7 => byte == b'-',
        _ => byte.is_ascii_digit(),
    });
    (shaped && !day.starts_with("000") && !day.starts_with("1753")).then(|| day.to_owned())
}

/// `text` without control characters and cut; none when nothing is left.
fn clean(text: Option<String>) -> Option<String> {
    let text: String = text?
        .chars()
        .filter(|letter| !letter.is_control())
        .take(MAX_DESCRIPTION)
        .collect();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[derive(Deserialize)]
struct Titles {
    #[serde(default)]
    titles: Vec<Title>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Title {
    media_item_type: Option<String>,
    achievement: Option<Sums>,
    title_history: Option<History>,
}

impl Title {
    /// Whether it is a game of the Xbox 360.
    fn is_old(&self) -> bool {
        let kind = self.media_item_type.as_deref();
        kind.is_some_and(|kind| XBOX_360.contains(&kind))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sums {
    #[serde(default)]
    current_gamerscore: u32,
    #[serde(default)]
    total_gamerscore: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct History {
    last_time_played: Option<String>,
}

#[derive(Deserialize)]
struct Stats {
    #[serde(default)]
    statlistscollection: Vec<StatList>,
}

#[derive(Deserialize)]
struct StatList {
    #[serde(default)]
    stats: Vec<Stat>,
}

#[derive(Deserialize)]
struct Stat {
    name: Option<String>,
    value: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page<T> {
    // Without a default, as `T` need not have one.
    achievements: Vec<T>,
    paging_info: Option<Paging>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Paging {
    continuation_token: Option<String>,
}

/// An achievement of an Xbox One or Series game.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Modern {
    name: Option<String>,
    description: Option<String>,
    locked_description: Option<String>,
    #[serde(default)]
    is_secret: bool,
    progress_state: Option<String>,
    progression: Option<Progression>,
    #[serde(default)]
    media_assets: Vec<Media>,
    #[serde(default)]
    rewards: Vec<Reward>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Progression {
    time_unlocked: Option<String>,
    #[serde(default)]
    requirements: Vec<Requirement>,
}

#[derive(Deserialize)]
struct Requirement {
    current: Option<String>,
    target: Option<String>,
}

#[derive(Deserialize)]
struct Media {
    #[serde(rename = "type")]
    kind: Option<String>,
    url: Option<String>,
}

#[derive(Deserialize)]
struct Reward {
    #[serde(rename = "type")]
    kind: Option<String>,
    value: Option<String>,
}

/// An achievement of an Xbox 360 game.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Old {
    id: i64,
    name: Option<String>,
    description: Option<String>,
    locked_description: Option<String>,
    #[serde(default)]
    is_secret: bool,
    gamerscore: Option<u32>,
    time_unlocked: Option<String>,
}

/// How far `requirements` are, together, from 0 to 100; none when none of
/// them says so.
fn percent(requirements: &[Requirement]) -> Option<u8> {
    let number = |text: &Option<String>| text.as_ref()?.trim().parse::<f64>().ok();
    let shares: Vec<f64> = requirements
        .iter()
        .filter_map(|requirement| {
            let target = number(&requirement.target).filter(|target| *target > 0.0)?;
            let current = number(&requirement.current).unwrap_or(0.0);
            Some((current / target).clamp(0.0, 1.0))
        })
        .collect();
    if shares.is_empty() {
        return None;
    }
    // Rounded down, as only the end is all of it.
    Some((shares.iter().sum::<f64>() / shares.len() as f64 * 100.0) as u8)
}

/// What an achievement shows: a locked secret one gives nothing away, though
/// the service names it.
fn shown(achievement: Achievement, secret: bool) -> Achievement {
    match achievement.state {
        AchievementState::Locked(_) if secret => Achievement {
            name: None,
            description: None,
            score: None,
            state: AchievementState::Locked(None),
            icon: None,
        },
        _ => achievement,
    }
}

impl From<Modern> for Achievement {
    fn from(from: Modern) -> Self {
        let unlocked = from.progress_state.as_deref() == Some("Achieved");
        let icon = from
            .media_assets
            .iter()
            .find(|media| media.kind.as_deref() == Some("Icon"))
            .and_then(|media| PictureName::of(media.url.as_deref()?));
        let score = from
            .rewards
            .iter()
            .find(|reward| reward.kind.as_deref() == Some("Gamerscore"))
            .and_then(|reward| reward.value.as_ref()?.parse().ok());
        let state = if unlocked {
            let time = from
                .progression
                .as_ref()
                .and_then(|progression| progression.time_unlocked.as_deref());
            AchievementState::Unlocked(day(time))
        } else {
            AchievementState::Locked(
                from.progression
                    .and_then(|progression| percent(&progression.requirements)),
            )
        };
        let description = if unlocked {
            clean(from.description)
        } else {
            clean(from.locked_description).or(clean(from.description))
        };
        let achievement = Self {
            name: from.name.as_deref().and_then(title_hub::clean_name),
            description,
            score,
            state,
            icon,
        };
        shown(achievement, from.is_secret)
    }
}

/// Puts those unlocked first, the last unlocked first, and leaves the others
/// as the service has them.
fn in_order(achievements: &mut [Achievement]) {
    achievements.sort_by(|a, b| match (&a.state, &b.state) {
        (AchievementState::Unlocked(a), AchievementState::Unlocked(b)) => b.cmp(a),
        (AchievementState::Unlocked(_), AchievementState::Locked(_)) => std::cmp::Ordering::Less,
        (AchievementState::Locked(_), AchievementState::Unlocked(_)) => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Equal,
    });
}

/// The requests about one user, for one game.
struct Asker<'a> {
    api: &'a XboxApi,
    token: &'a XboxToken,
    language: &'a str,
    xuid: &'a str,
    title: String,
}

impl Asker<'_> {
    async fn title(&self) -> Result<Option<Title>, ApiError> {
        let path = format!(
            "/users/xuid({})/titles/titleid({})/decoration/achievement,titlehistory",
            self.xuid, self.title
        );
        let target = Target {
            service: Service::XboxTitleHub,
            contract: "2",
            path: &path,
            query: &[],
            limit: USUAL_LIMIT,
        };
        let answer: Titles = self.api.get(self.token, self.language, &target).await?;
        Ok(answer.titles.into_iter().next())
    }

    async fn minutes(&self) -> Result<Option<u64>, ApiError> {
        let target = Target {
            service: Service::XboxUserStats,
            contract: "2",
            path: "/batch",
            query: &[],
            limit: USUAL_LIMIT,
        };
        let body = json!({
            "arrangebyfield": "xuid",
            "xuids": [self.xuid],
            "stats": [{ "name": MINUTES_PLAYED, "titleId": self.title }],
        });
        let answer: Stats = self
            .api
            .post(self.token, self.language, &target, &body)
            .await?;
        Ok(answer
            .statlistscollection
            .into_iter()
            .flat_map(|list| list.stats)
            .find(|stat| stat.name.as_deref() == Some(MINUTES_PLAYED))
            .and_then(|stat| stat.value?.parse().ok()))
    }

    /// Every page of the list `list` of the achievements service.
    async fn pages<T: serde::de::DeserializeOwned>(
        &self,
        list: &str,
        contract: &'static str,
    ) -> Result<Vec<T>, ApiError> {
        let path = format!("/users/xuid({})/{list}", self.xuid);
        let mut all = Vec::new();
        let mut next: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let mut query = vec![("titleId", self.title.as_str()), ("maxItems", PAGE)];
            if let Some(next) = &next {
                query.push(("continuationToken", next));
            }
            let target = Target {
                service: Service::XboxAchievements,
                contract,
                path: &path,
                query: &query,
                limit: USUAL_LIMIT,
            };
            let page: Page<T> = self.api.get(self.token, self.language, &target).await?;
            all.extend(page.achievements);
            next = page
                .paging_info
                .and_then(|paging| paging.continuation_token)
                .filter(|token| !token.is_empty());
            if next.is_none() {
                break;
            }
        }
        Ok(all)
    }

    async fn modern(&self) -> Result<Vec<Achievement>, ApiError> {
        let all: Vec<Modern> = self.pages("achievements", "2").await?;
        Ok(all.into_iter().map(Achievement::from).collect())
    }

    /// Those of an Xbox 360 game. The list of all of them does not say which
    /// are earned; that of those earned does.
    async fn old(&self) -> Result<Vec<Achievement>, ApiError> {
        let (all, earned) = tokio::try_join!(
            self.pages::<Old>("titleachievements", "1"),
            self.pages::<Old>("achievements", "1"),
        )?;
        let mut earned: HashMap<i64, Old> = earned.into_iter().map(|one| (one.id, one)).collect();
        let mut achievements = Vec::with_capacity(all.len());
        for one in all {
            let got = earned.remove(&one.id);
            achievements.push(old_achievement(one, got));
        }
        // One that the full list lacks is still the user's.
        achievements.extend(earned.into_values().map(|one| {
            let time = one.time_unlocked.clone();
            Achievement {
                state: AchievementState::Unlocked(day(time.as_deref())),
                ..old_achievement(one, None)
            }
        }));
        Ok(achievements)
    }
}

fn old_achievement(one: Old, earned: Option<Old>) -> Achievement {
    let secret = one.is_secret && earned.is_none();
    let (state, description) = match earned {
        Some(earned) => (
            AchievementState::Unlocked(day(earned.time_unlocked.as_deref())),
            clean(earned.description).or(clean(one.description)),
        ),
        None => (
            AchievementState::Locked(None),
            clean(one.locked_description).or(clean(one.description)),
        ),
    };
    let achievement = Achievement {
        name: one.name.as_deref().and_then(title_hub::clean_name),
        description,
        score: one.gamerscore,
        state,
        icon: None,
    };
    shown(achievement, secret)
}

/// Asks what the user of `token` did in the game `title_id`, with texts in
/// `language`. An error only when no service answered.
pub(crate) async fn ask(
    api: &XboxApi,
    token: &XboxToken,
    language: &str,
    title_id: u32,
) -> Result<GameProgress, ApiError> {
    let asker = Asker {
        api,
        token,
        language,
        xuid: token.xuid.as_deref().ok_or(ApiError::NoToken)?,
        title: title_id.to_string(),
    };
    let known = async {
        let title = asker.title().await;
        let old = matches!(&title, Ok(Some(title)) if title.is_old());
        let achievements = if old {
            asker.old().await
        } else {
            asker.modern().await
        };
        (title, achievements)
    };
    let ((title, achievements), minutes) = tokio::join!(known, asker.minutes());
    if let (Err(error), Err(_), Err(_)) = (&title, &achievements, &minutes) {
        return Err(*error);
    }
    let title = title.ok().flatten();
    let achievements = achievements.ok().map(|mut achievements| {
        in_order(&mut achievements);
        achievements
    });
    Ok(GameProgress {
        last_played: title.as_ref().and_then(|title| {
            let history = title.title_history.as_ref()?;
            day(history.last_time_played.as_deref())
        }),
        minutes: minutes.ok().flatten().filter(|minutes| *minutes > 0),
        score: title
            .and_then(|title| title.achievement)
            .filter(|sums| sums.total_gamerscore > 0)
            .map(|sums| (sums.current_gamerscore, sums.total_gamerscore)),
        achievements,
    })
}

/// Asks for the achievements of the game `title_id` alone (#260). `old` is
/// whether it is an Xbox 360's, once that is known.
pub(crate) async fn achievements(
    api: &XboxApi,
    token: &XboxToken,
    language: &str,
    title_id: u32,
    old: &mut Option<bool>,
) -> Result<Vec<Achievement>, ApiError> {
    let asker = Asker {
        api,
        token,
        language,
        xuid: token.xuid.as_deref().ok_or(ApiError::NoToken)?,
        title: title_id.to_string(),
    };
    let is_old = match *old {
        Some(is_old) => is_old,
        None => {
            // One without a history yet is not that old.
            let is_old = asker.title().await?.as_ref().is_some_and(Title::is_old);
            *old = Some(is_old);
            is_old
        }
    };
    if is_old {
        asker.old().await
    } else {
        asker.modern().await
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path, query_param, query_param_is_missing},
    };

    use super::*;
    use crate::xbox_api::tests::{XUID, token};

    const SERVICES: [Service; 3] = [
        Service::XboxTitleHub,
        Service::XboxUserStats,
        Service::XboxAchievements,
    ];

    async fn asked(server: &MockServer) -> Result<GameProgress, ApiError> {
        let api = XboxApi::new()
            .unwrap()
            .with_base_url(&SERVICES, &server.uri());
        ask(&api, &token(), "en", 7).await
    }

    async fn title(server: &MockServer, kind: &str) {
        let answer = json!({ "xuid": XUID, "titles": [{
            "mediaItemType": kind,
            "achievement": { "currentGamerscore": 40, "totalGamerscore": 1000, "totalAchievements": 0 },
            "titleHistory": { "lastTimePlayed": "2026-11-12T20:15:00.1234567Z" },
        }] });
        Mock::given(method("GET"))
            .and(path(format!(
                "/users/xuid({XUID})/titles/titleid(7)/decoration/achievement,titlehistory"
            )))
            .respond_with(ResponseTemplate::new(200).set_body_json(answer))
            .mount(server)
            .await;
    }

    async fn minutes(server: &MockServer, stat: Value) {
        Mock::given(method("POST"))
            .and(path("/batch"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({ "groups": [], "statlistscollection": [{ "stats": [stat] }] }),
            ))
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn a_modern_game_has_its_pages_in_order_and_hides_what_is_secret() {
        let server = MockServer::start().await;
        title(&server, "Application").await;
        minutes(&server, json!({ "name": "MinutesPlayed", "value": "90" })).await;
        let list = format!("/users/xuid({XUID})/achievements");
        let one = |name: &str, state: &str, time: &str| {
            json!({
                "name": name,
                "description": "Done",
                "lockedDescription": "Do it",
                "isSecret": name == "Twist",
                "progressState": state,
                "progression": { "timeUnlocked": time, "requirements": [
                    { "current": "3", "target": "8" },
                    { "current": null, "target": "8" },
                ] },
                "mediaAssets": [{ "type": "Icon", "url": "https://images-eds-ssl.xboxlive.com/image?url=x" }],
                "rewards": [{ "type": "Gamerscore", "value": "15" }],
            })
        };
        let never = "0001-01-01T00:00:00.0000000Z";
        for (next, body) in [
            (
                None,
                json!({ "achievements": [
                    one("Later", "NotStarted", never),
                    one("First", "Achieved", "2026-01-02T00:00:00Z"),
                ], "pagingInfo": { "continuationToken": "2", "totalRecords": 4 } }),
            ),
            (
                Some("2"),
                json!({ "achievements": [
                    one("Twist", "InProgress", never),
                    one("Last", "Achieved", "2026-02-03T00:00:00Z"),
                ], "pagingInfo": { "continuationToken": null, "totalRecords": 4 } }),
            ),
        ] {
            let mock = Mock::given(method("GET"))
                .and(path(&list))
                .and(header("x-xbl-contract-version", "2"));
            let mock = match next {
                Some(next) => mock.and(query_param("continuationToken", next)),
                None => mock.and(query_param_is_missing("continuationToken")),
            };
            mock.respond_with(ResponseTemplate::new(200).set_body_json(body))
                .expect(1)
                .mount(&server)
                .await;
        }

        let progress = asked(&server).await.unwrap();

        assert_eq!(progress.last_played.as_deref(), Some("2026-11-12"));
        assert_eq!(progress.minutes, Some(90));
        assert_eq!(progress.score, Some((40, 1000)));
        let icon = PictureName::of("https://images-eds-ssl.xboxlive.com/image?url=x");
        let achievement = |name: &str, description: &str, state| Achievement {
            name: Some(name.to_owned()),
            description: Some(description.to_owned()),
            score: Some(15),
            state,
            icon: icon.clone(),
        };
        let on = |day: &str| AchievementState::Unlocked(Some(day.to_owned()));
        assert_eq!(
            progress.achievements.unwrap(),
            [
                achievement("Last", "Done", on("2026-02-03")),
                achievement("First", "Done", on("2026-01-02")),
                achievement("Later", "Do it", AchievementState::Locked(Some(18))),
                Achievement {
                    name: None,
                    description: None,
                    score: None,
                    state: AchievementState::Locked(None),
                    icon: None,
                },
            ]
        );
    }

    #[tokio::test]
    async fn an_xbox_360_game_joins_its_two_lists() {
        let server = MockServer::start().await;
        title(&server, "Xbox360Game").await;
        minutes(&server, json!({ "name": "MinutesPlayed" })).await;
        let one = |id: i64, unlocked: bool| {
            json!({
                "id": id, "name": format!("No. {id}"), "description": "Done",
                "lockedDescription": "Do it", "gamerscore": 10, "isSecret": id == 3,
                "unlocked": unlocked,
                "timeUnlocked": if unlocked { "2010-05-06T07:08:09Z" } else { "0001-01-01T00:00:00Z" },
            })
        };
        for (list, body) in [
            (
                "titleachievements",
                json!([one(1, false), one(2, false), one(3, false)]),
            ),
            ("achievements", json!([one(2, true)])),
        ] {
            Mock::given(method("GET"))
                .and(path(format!("/users/xuid({XUID})/{list}")))
                .and(header("x-xbl-contract-version", "1"))
                .respond_with(
                    ResponseTemplate::new(200).set_body_json(json!({ "achievements": body })),
                )
                .expect(1)
                .mount(&server)
                .await;
        }

        let progress = asked(&server).await.unwrap();

        assert_eq!(progress.minutes, None, "it does not say");
        let shown: Vec<(Option<String>, AchievementState)> = progress
            .achievements
            .unwrap()
            .into_iter()
            .map(|one| (one.name, one.state))
            .collect();
        assert_eq!(
            shown,
            [
                (
                    Some("No. 2".to_owned()),
                    AchievementState::Unlocked(Some("2010-05-06".to_owned()))
                ),
                (Some("No. 1".to_owned()), AchievementState::Locked(None)),
                (None, AchievementState::Locked(None)),
            ]
        );
    }

    #[tokio::test]
    async fn a_service_that_fails_leaves_what_the_others_gave() {
        let server = MockServer::start().await;
        title(&server, "Application").await;
        let progress = asked(&server).await.unwrap();
        assert_eq!(progress.score, Some((40, 1000)));
        assert_eq!((progress.minutes, progress.achievements), (None, None));

        let server = MockServer::start().await;
        assert_eq!(asked(&server).await, Err(ApiError::Refused), "none did");
    }

    #[test]
    fn a_day_is_read_and_never_is_none() {
        assert_eq!(day(Some("2026-12-26T01:02:03Z")).unwrap(), "2026-12-26");
        for none in [
            None,
            Some("0001-01-01T00:00:00Z"),
            Some("yesterday!"),
            Some("2026"),
        ] {
            assert_eq!(day(none), None, "{none:?}");
        }
    }
}
