//! Whether a newer release is out (#218): one request to GitHub at a start of
//! the window, only when the user said yes to it.
//!
//! The request names no account, version or computer. Of the answer only
//! three numbers are used, so a false one can at worst name a release that
//! does not exist.

use std::fmt;

use reqwest::header::{ACCEPT, USER_AGENT};
use seriousx_auth::{AuthError, Endpoints, Http, Service};

use crate::{
    question::{Question, Words},
    text, theme,
};

const SERVICE: Service = Service::GitHub;
const LATEST: &str = "/repos/bizzehdee/seriousx/releases/latest";
/// What stands before the numbers of a release's tag.
const TAG_START: &str = "release/";
/// The page of a release, without its tag.
const PAGE: &str = "https://github.com/bizzehdee/seriousx/releases/tag/";
/// The longest number of a version taken, in digits.
const MAX_DIGITS: usize = 6;

/// Whether this build offers the check. A package repository, whose users
/// get new versions with their system's, sets the variable when it builds.
pub(crate) const OFFERED: bool = option_env!("SERIOUSX_UPDATED_BY_REPOSITORY").is_none();

/// The version of a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Version([u32; 3]);

impl Version {
    /// Of `X.Y.Z`, and nothing else.
    pub(crate) fn of(text: &str) -> Option<Self> {
        let mut numbers = text.split('.').map(|number| {
            let usable = (1..=MAX_DIGITS).contains(&number.len())
                && number.bytes().all(|byte| byte.is_ascii_digit());
            usable.then(|| number.parse().ok()).flatten()
        });
        let version = [numbers.next()??, numbers.next()??, numbers.next()??];
        numbers.next().is_none().then_some(Self(version))
    }

    /// This build's.
    fn running() -> Option<Self> {
        Self::of(env!("CARGO_PKG_VERSION"))
    }

    /// The page of its release.
    fn page(self) -> String {
        format!("{PAGE}{TAG_START}{self}")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

/// The part of GitHub's answer that is read.
#[derive(serde::Deserialize)]
struct Latest {
    tag_name: String,
}

/// Asks GitHub for the latest release. None when it is not newer than this
/// build, or its tag is not a release's.
pub(crate) async fn newer() -> Result<Option<Version>, AuthError> {
    newer_at(&Endpoints::production(), Version::running()).await
}

async fn newer_at(
    endpoints: &Endpoints,
    running: Option<Version>,
) -> Result<Option<Version>, AuthError> {
    let http = Http::new()?;
    let request = http
        .get(endpoints.url(SERVICE, LATEST))
        // GitHub refuses a request without one. It holds no version.
        .header(USER_AGENT, "seriousx")
        .header(ACCEPT, "application/vnd.github+json");
    let latest: Latest = http.send(SERVICE, request).await?.success_json()?;
    let latest = latest
        .tag_name
        .strip_prefix(TAG_START)
        .and_then(Version::of);
    Ok(latest.filter(|latest| running.is_some_and(|running| *latest > running)))
}

/// What the window shows of the check.
#[derive(Debug, Default)]
pub(crate) struct Releases {
    /// The question whether to check, while it is to be answered.
    pub(crate) question: Option<Question>,
    /// The release that is newer than this build, when one is known.
    pub(crate) newer: Option<Version>,
}

impl Releases {
    /// Asks whether to check, when that is to be asked. The answer ends it.
    pub(crate) fn ask(&mut self, ui: &egui::Ui) -> Option<bool> {
        let answer = self.question.as_mut()?.show(
            ui,
            "release question",
            &Words {
                title: text::release_question(),
                text: text::release_question_text(),
                quiet: text::release_question_later(),
                no: text::release_do_not_check(),
                yes: text::release_check(),
            },
        );
        if answer.is_some() {
            self.question = None;
        }
        answer
    }
}

/// A link to the page of `release`, with `line` as its text.
pub(crate) fn link(ui: &mut egui::Ui, release: Version, line: String) {
    // No wider than its text, which a column would make it.
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
        ui.hyperlink_to(theme::quiet(line).underline(), release.page())
    });
}

#[cfg(test)]
mod tests {
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path},
    };

    use super::*;
    use crate::{platform_output::is_openable, theme::testing};

    fn version(text: &str) -> Version {
        Version::of(text).unwrap()
    }

    /// What a check by version 0.9.0 finds when GitHub answers `answer`.
    async fn found(answer: ResponseTemplate) -> Result<Option<Version>, AuthError> {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(LATEST))
            .and(header("user-agent", "seriousx"))
            .respond_with(answer)
            .expect(1)
            .mount(&server)
            .await;
        let endpoints = Endpoints::production()
            .with_base_url(SERVICE, &server.uri())
            .unwrap();
        let found = newer_at(&endpoints, Version::of("0.9.0")).await;
        let requests = server.received_requests().await.unwrap();
        for name in ["authorization", "cookie"] {
            assert!(!requests[0].headers.contains_key(name), "{name}");
        }
        found
    }

    fn tagged(tag: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "tag_name": tag,
            "html_url": "https://elsewhere.example/",
        }))
    }

    #[test]
    fn a_version_is_three_numbers_and_nothing_else() {
        assert_eq!(version("0.10.2").to_string(), "0.10.2");
        assert!(version("0.10.0") > version("0.9.9"));
        assert!(version("1.0.0") > version("0.99.99"));
        for odd in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "+1.2.3",
            "1..3",
            "v1.2.3",
            "1.2.3-rc1",
            " 1.2.3",
            "1.2.3/../x",
            "1.2.9999999",
        ] {
            assert_eq!(Version::of(odd), None, "{odd}");
        }
        assert!(Version::running().is_some());
    }

    #[tokio::test]
    async fn only_a_newer_release_is_found() {
        for (tag, wanted) in [
            ("release/0.10.0", Some("0.10.0")),
            ("release/0.9.0", None),
            ("release/0.8.9", None),
            ("0.10.0", None),
            ("release/0.10.0-rc1", None),
            ("release/../../evil", None),
        ] {
            assert_eq!(
                found(tagged(tag)).await.unwrap(),
                wanted.map(version),
                "{tag}"
            );
        }
    }

    #[tokio::test]
    async fn a_failure_finds_nothing() {
        for answer in [
            ResponseTemplate::new(403),
            ResponseTemplate::new(302).insert_header("Location", "https://elsewhere.example/"),
            ResponseTemplate::new(200).set_body_string("not json"),
            ResponseTemplate::new(200).set_body_string("{}"),
            ResponseTemplate::new(200).set_body_bytes(vec![b' '; 2 * 1024 * 1024]),
        ] {
            assert!(found(answer).await.is_err());
        }
    }

    #[test]
    fn the_link_is_the_page_of_the_release() {
        let page = version("0.4.0").page();
        assert_eq!(
            page,
            "https://github.com/bizzehdee/seriousx/releases/tag/release/0.4.0"
        );
        assert!(is_openable(&page));
    }

    /// The answer after a click on `button`, or after `key`.
    fn answered(button: Option<&str>, key: Option<egui::Key>) -> Option<bool> {
        let context = theme::new_context();
        let mut releases = Releases {
            question: Some(Question::new()),
            newer: None,
        };
        let mut answer = None;
        let mut frame = |events| {
            testing::frame(&context, egui::vec2(1280.0, 720.0), events, |ui| {
                answer = answer.or(releases.ask(ui));
            })
        };
        frame(Vec::new());
        let texts = frame(Vec::new());
        if let Some(button) = button {
            frame(testing::click_on(&texts, button));
        }
        if let Some(key) = key {
            frame(crate::ui_pad::events_for_key(key));
        }
        frame(Vec::new());
        assert_eq!(answer.is_some(), releases.question.is_none());
        answer
    }

    #[test]
    fn only_the_button_that_says_so_turns_the_check_on() {
        assert_eq!(answered(None, None), None);
        assert_eq!(answered(Some("Check"), None), Some(true));
        assert_eq!(answered(Some("Do not check"), None), Some(false));
        assert_eq!(answered(None, Some(egui::Key::Escape)), Some(false));
        // The button that has the focus.
        assert_eq!(answered(None, Some(egui::Key::Enter)), Some(false));
    }
}
