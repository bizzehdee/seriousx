//! When the library's games were last played, and for how long, for its order
//! (#259, [record](../../../docs/decisions/game-details.md)). Held in memory
//! only, and never logged, as it says what the user plays.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::json;
use seriousx_auth::{Service, XboxToken};

use crate::{
    console_library::time_key,
    game_progress::MINUTES_PLAYED,
    xbox_api::{ApiError, Target, USUAL_LIMIT, XboxApi},
};

/// The largest history read, in bytes: about 700 are one title's.
const HISTORY_LIMIT: usize = 8 * 1024 * 1024;
/// How many games are asked about in one request. With 100, the service was
/// seen to leave some out.
const BATCH: usize = 50;

/// What is asked for next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Wanted {
    /// When each title was last played.
    Times,
    /// How long these titles were played.
    Minutes(Vec<u32>),
}

/// What came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Answer {
    /// The times, by title ID, as the service writes them.
    Times(HashMap<u32, String>),
    /// The minutes; none for a title that the service has none for.
    Minutes(HashMap<u32, Option<u64>>),
}

/// The times and the minutes, as far as they are known.
#[derive(Debug, Default)]
pub(crate) struct PlayHistory {
    times: Option<HashMap<u32, String>>,
    /// The minutes of each title, with the time that it was last played then:
    /// they are asked for again only for one played since.
    minutes: HashMap<u32, (String, Option<u64>)>,
    /// Whether the times are to be asked for again.
    stale: bool,
    pub(crate) asking: bool,
    pub(crate) failed: bool,
}

impl PlayHistory {
    /// The library opened: games may have been played since.
    pub(crate) fn opened(&mut self) {
        self.stale = true;
        self.failed = false;
    }

    /// The request was given up, and is made again when it is wanted.
    pub(crate) fn given_up(&mut self) {
        self.asking = false;
    }

    /// What to ask for next, for the titles `titles`; `minutes` is whether
    /// the minutes are wanted too. Counts as asked then.
    pub(crate) fn take_wanted(
        &mut self,
        titles: impl Iterator<Item = u32>,
        minutes: bool,
    ) -> Option<Wanted> {
        if self.asking || self.failed {
            return None;
        }
        let wanted = match &self.times {
            Some(times) if !self.stale => {
                if !minutes {
                    return None;
                }
                let mut unknown: Vec<u32> = titles
                    .filter(|title| {
                        let known = self.minutes.get(title).map(|(time, _)| time);
                        // One never played has no minutes.
                        let time = times.get(title);
                        time.is_some() && time != known
                    })
                    .collect();
                unknown.sort_unstable();
                unknown.dedup();
                unknown.truncate(BATCH);
                if unknown.is_empty() {
                    return None;
                }
                Wanted::Minutes(unknown)
            }
            _ => Wanted::Times,
        };
        self.asking = true;
        Some(wanted)
    }

    pub(crate) fn answered(&mut self, result: Result<Answer, ApiError>) {
        self.asking = false;
        match result {
            Ok(Answer::Times(times)) => {
                self.times = Some(times);
                self.stale = false;
            }
            Ok(Answer::Minutes(minutes)) => {
                let times = self.times.as_ref();
                self.minutes
                    .extend(minutes.into_iter().filter_map(|(title, minutes)| {
                        let time = times?.get(&title)?.clone();
                        Some((title, (time, minutes)))
                    }));
            }
            Err(_) => self.failed = true,
        }
    }

    /// When the title was last played.
    pub(crate) fn time(&self, title: u32) -> Option<&str> {
        Some(self.times.as_ref()?.get(&title)?)
    }

    /// How many minutes it was played.
    pub(crate) fn minutes(&self, title: u32) -> Option<u64> {
        self.minutes.get(&title)?.1
    }
}

#[derive(Deserialize)]
struct Titles {
    #[serde(default)]
    titles: Vec<Title>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Title {
    title_id: Option<String>,
    modern_title_id: Option<String>,
    title_history: Option<Times>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Times {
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
    titleid: Option<String>,
    value: Option<String>,
}

/// Asks for what is `wanted` about the user of `token`.
pub(crate) async fn ask(
    api: &XboxApi,
    token: &XboxToken,
    language: &str,
    wanted: Wanted,
) -> Result<Answer, ApiError> {
    let xuid = token.xuid.as_deref().ok_or(ApiError::NoToken)?;
    match wanted {
        Wanted::Times => times(api, token, language, xuid).await.map(Answer::Times),
        Wanted::Minutes(titles) => minutes(api, token, language, xuid, &titles)
            .await
            .map(Answer::Minutes),
    }
}

async fn times(
    api: &XboxApi,
    token: &XboxToken,
    language: &str,
    xuid: &str,
) -> Result<HashMap<u32, String>, ApiError> {
    let path = format!("/users/xuid({xuid})/titles/titlehistory/decoration/titlehistory");
    let target = Target {
        service: Service::XboxTitleHub,
        contract: "2",
        path: &path,
        query: &[],
        limit: HISTORY_LIMIT,
    };
    let answer: Titles = api.get(token, language, &target).await?;
    let mut times = HashMap::new();
    for title in answer.titles {
        let Some(time) = title
            .title_history
            .and_then(|history| history.last_time_played)
            .filter(|time| time_key(time).is_some())
        else {
            continue;
        };
        // The library may know it by either.
        for id in [title.title_id, title.modern_title_id]
            .into_iter()
            .flatten()
        {
            if let Ok(id) = id.parse::<u32>() {
                times.insert(id, time.clone());
            }
        }
    }
    Ok(times)
}

async fn minutes(
    api: &XboxApi,
    token: &XboxToken,
    language: &str,
    xuid: &str,
    titles: &[u32],
) -> Result<HashMap<u32, Option<u64>>, ApiError> {
    let target = Target {
        service: Service::XboxUserStats,
        contract: "2",
        path: "/batch",
        query: &[],
        limit: USUAL_LIMIT,
    };
    let stats: Vec<_> = titles
        .iter()
        .map(|title| json!({ "name": MINUTES_PLAYED, "titleId": title.to_string() }))
        .collect();
    let body = json!({ "arrangebyfield": "xuid", "xuids": [xuid], "stats": stats });
    let answer: Stats = api.post(token, language, &target, &body).await?;
    // One that is left out has none, and is not asked for again.
    let mut minutes: HashMap<u32, Option<u64>> =
        titles.iter().map(|title| (*title, None)).collect();
    let stats = answer
        .statlistscollection
        .into_iter()
        .flat_map(|list| list.stats);
    for stat in stats.filter(|stat| stat.name.as_deref() == Some(MINUTES_PLAYED)) {
        if let Some(title) = stat.titleid.and_then(|id| id.parse().ok())
            && let Some(minutes) = minutes.get_mut(&title)
        {
            *minutes = stat.value.and_then(|value| value.parse().ok());
        }
    }
    Ok(minutes)
}

#[cfg(test)]
mod tests {
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_partial_json, method, path},
    };

    use super::*;
    use crate::xbox_api::tests::{XUID, token};

    async fn answered(server: &MockServer, wanted: Wanted) -> Result<Answer, ApiError> {
        let services = [Service::XboxTitleHub, Service::XboxUserStats];
        let api = XboxApi::new()
            .unwrap()
            .with_base_url(&services, &server.uri());
        ask(&api, &token(), "en", wanted).await
    }

    #[tokio::test]
    async fn the_times_are_those_of_every_title_that_has_one() {
        let server = MockServer::start().await;
        let title = |id: &str, modern: Option<&str>, time: &str| {
            json!({
                "titleId": id, "modernTitleId": modern, "name": "x",
                "titleHistory": { "lastTimePlayed": time },
            })
        };
        Mock::given(method("GET"))
            .and(path(format!(
                "/users/xuid({XUID})/titles/titlehistory/decoration/titlehistory"
            )))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "titles": [
                title("7", Some("70"), "2026-12-01T10:00:00Z"),
                title("8", None, "yesterday"),
                title("many", None, "2026-12-01T10:00:00Z"),
                { "titleId": "9" },
            ] })))
            .expect(1)
            .mount(&server)
            .await;
        let time = "2026-12-01T10:00:00Z".to_owned();
        let wanted = HashMap::from([(7, time.clone()), (70, time)]);
        assert_eq!(
            answered(&server, Wanted::Times).await,
            Ok(Answer::Times(wanted))
        );
    }

    #[tokio::test]
    async fn the_minutes_are_matched_by_title_and_one_left_out_has_none() {
        let server = MockServer::start().await;
        let stat = |id: &str, value: Option<&str>| json!({ "name": MINUTES_PLAYED, "titleid": id, "value": value });
        Mock::given(method("POST"))
            .and(path("/batch"))
            .and(body_partial_json(json!({ "xuids": [XUID], "stats": [
                { "name": MINUTES_PLAYED, "titleId": "7" }, { "titleId": "8" },
                { "titleId": "9" },
            ] })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "statlistscollection": [{ "stats": [
                    stat("9", Some("150")), stat("7", None), stat("5", Some("1")),
                ] }],
            })))
            .expect(1)
            .mount(&server)
            .await;
        let minutes = HashMap::from([(7, None), (8, None), (9, Some(150))]);
        assert_eq!(
            answered(&server, Wanted::Minutes(vec![7, 8, 9])).await,
            Ok(Answer::Minutes(minutes))
        );
    }

    #[test]
    fn only_what_is_not_known_is_asked_for() {
        let mut history = PlayHistory::default();
        let time = |day: u32| format!("2026-12-{day:02}T10:00:00Z");
        let times = |days: &[(u32, u32)]| {
            let times = days.iter().map(|(title, day)| (*title, time(*day)));
            Ok(Answer::Times(times.collect()))
        };
        let titles = || [3, 1, 2, 1].into_iter();
        assert_eq!(history.take_wanted(titles(), false), Some(Wanted::Times));
        assert_eq!(history.take_wanted(titles(), true), None, "being asked");
        history.answered(times(&[(1, 5), (2, 6)]));
        assert_eq!(history.time(1), Some("2026-12-05T10:00:00Z"));
        assert_eq!(history.take_wanted(titles(), false), None);

        let wanted = history.take_wanted(titles(), true);
        assert_eq!(
            wanted,
            Some(Wanted::Minutes(vec![1, 2])),
            "3 was never played"
        );
        let minutes = HashMap::from([(1, Some(90)), (2, None)]);
        history.answered(Ok(Answer::Minutes(minutes)));
        assert_eq!((history.minutes(1), history.minutes(2)), (Some(90), None));
        assert_eq!(history.take_wanted(titles(), true), None);

        // One of them was played since.
        history.opened();
        assert_eq!(history.take_wanted(titles(), true), Some(Wanted::Times));
        history.answered(times(&[(1, 9), (2, 6)]));
        assert_eq!(
            history.minutes(1),
            Some(90),
            "shown until the new ones come"
        );
        let wanted = history.take_wanted(titles(), true);
        assert_eq!(wanted, Some(Wanted::Minutes(vec![1])));

        history.answered(Err(ApiError::Unreachable));
        assert_eq!(
            history.take_wanted(titles(), true),
            None,
            "until it opens again"
        );
        history.opened();
        assert_eq!(history.take_wanted(titles(), true), Some(Wanted::Times));
    }

    #[test]
    fn many_titles_are_asked_about_in_batches() {
        let mut history = PlayHistory::default();
        let time = "2026-12-05T10:00:00Z".to_owned();
        let times = (0..120).map(|title| (title, time.clone())).collect();
        history.answered(Ok(Answer::Times(times)));
        let mut asked = Vec::new();
        while let Some(Wanted::Minutes(titles)) = history.take_wanted(0..120, true) {
            asked.push(titles.len());
            let minutes = titles.into_iter().map(|title| (title, Some(1))).collect();
            history.answered(Ok(Answer::Minutes(minutes)));
        }
        assert_eq!(asked, [50, 50, 20]);
    }
}
