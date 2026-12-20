//! The name of a title from Xbox Live's title service, TitleHub
//! ([record](../../../docs/decisions/m7-title-name.md)). The requests are
//! those of `xbox-webapi-python` (see `research/`).
//!
//! Nothing of a request or its answer is logged: they name the user and
//! what the user plays.

use std::ffi::OsString;

use reqwest::header::{ACCEPT_LANGUAGE, AUTHORIZATION};
use serde::Deserialize;
use serde_json::json;
use seriousx_auth::{AuthError, Endpoints, Http, Reply, Service, XboxToken};

use crate::title_info::TitleInfo;

const SERVICE: Service = Service::XboxTitleHub;
const CONTRACT_HEADER: &str = "x-xbl-contract-version";
const CONTRACT_VERSION: &str = "2";
/// The fields of a title in an answer: its details, which hold the name.
const FIELDS: &str = "detail";
/// The longest name shown, in characters.
const MAX_NAME_CHARS: usize = 100;
/// The language when the environment names none.
const DEFAULT_LANGUAGE: &str = "en-US";

/// Asks TitleHub for the names of titles.
pub(crate) struct TitleHub {
    http: Http,
    endpoints: Endpoints,
    language: String,
}

/// Which request found no name, for the log.
#[derive(Debug, Clone, Copy)]
enum Lookup {
    ByTitleId,
    ByPackage,
}

#[derive(Deserialize)]
struct Answer {
    titles: Vec<Title>,
}

#[derive(Deserialize)]
struct Title {
    name: Option<String>,
}

impl TitleHub {
    /// A client for the production service, in the user's language.
    pub(crate) fn new() -> Result<Self, AuthError> {
        Ok(Self {
            http: Http::new()?,
            endpoints: Endpoints::production(),
            language: accept_language(|name| std::env::var_os(name)),
        })
    }

    /// Sends every request to `base_url`, for a test's local server.
    #[cfg(test)]
    pub(crate) fn with_base_url(
        mut self,
        base_url: &str,
    ) -> Result<Self, seriousx_auth::InvalidEndpoint> {
        self.endpoints = self.endpoints.with_base_url(SERVICE, base_url)?;
        Ok(self)
    }

    /// The name of `title`, asked with `token`, a token for the Xbox web
    /// API: by title ID when the token names the user, then by package
    /// name when the title has one.
    pub(crate) async fn name(&self, token: &XboxToken, title: &TitleInfo) -> Option<String> {
        if let Some(xuid) = &token.xuid {
            let path = format!(
                "/users/xuid({xuid})/titles/titleid({})/decoration/{FIELDS}",
                title.number()
            );
            let request = self.http.get(self.endpoints.url(SERVICE, &path));
            if let Some(name) = self.ask(token, request, Lookup::ByTitleId).await {
                return Some(name);
            }
        }
        let package = title.package.as_ref()?;
        let path = format!("/titles/batch/decoration/{FIELDS}");
        let request = self
            .http
            .post(self.endpoints.url(SERVICE, &path))
            .json(&json!({ "pfns": [package], "windowsPhoneProductIds": [] }));
        self.ask(token, request, Lookup::ByPackage).await
    }

    fn with_headers(
        &self,
        token: &XboxToken,
        request: reqwest::RequestBuilder,
    ) -> reqwest::RequestBuilder {
        request
            .header(CONTRACT_HEADER, CONTRACT_VERSION)
            .header(ACCEPT_LANGUAGE, &self.language)
            .header(
                AUTHORIZATION,
                format!("XBL3.0 x={};{}", token.user_hash, token.token.expose()),
            )
    }

    async fn ask(
        &self,
        token: &XboxToken,
        request: reqwest::RequestBuilder,
        lookup: Lookup,
    ) -> Option<String> {
        let request = self.with_headers(token, request);
        match self.http.send(SERVICE, request).await {
            Ok(reply) if reply.status.is_success() => {
                let name = name_of(&reply);
                if name.is_none() {
                    tracing::info!(?lookup, "the title service gave no name");
                }
                name
            }
            Ok(reply) => {
                tracing::info!(
                    ?lookup,
                    status = reply.status.as_u16(),
                    "the title service gave no name"
                );
                None
            }
            Err(error) => {
                tracing::info!(?lookup, %error, "the title service could not be asked");
                None
            }
        }
    }
}

/// The art of titles (#212).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the command line uses it from #212's unit 5")
)]
mod art {
    use std::collections::HashMap;

    use serde::Deserialize;
    use serde_json::json;
    use seriousx_auth::XboxToken;

    use super::{SERVICE, TitleHub};

    /// The fields of a title for its art.
    const IMAGE_FIELDS: &str = "image";
    /// The most package family names in one request (#212).
    const MAX_BATCH: usize = 100;
    /// The kinds of image taken for a game's art, best first (#212).
    const ART_KINDS: [&str; 3] = ["BoxArt", "Poster", "Tile"];

    /// An answer with the `image` decoration.
    #[derive(Deserialize)]
    struct ImageAnswer {
        titles: Vec<ImageTitle>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct ImageTitle {
        pfn: Option<String>,
        display_image: Option<String>,
        #[serde(default)]
        images: Vec<Image>,
    }

    #[derive(Deserialize)]
    struct Image {
        url: Option<String>,
        #[serde(rename = "type")]
        kind: Option<String>,
    }

    impl TitleHub {
        /// The art's URL for each of `packages`, package family names, by
        /// package (#212): the first box art, else poster, else tile, else
        /// the display image. A package without one is left out, and so is
        /// every package of a batch that was not answered.
        pub(crate) async fn images(
            &self,
            token: &XboxToken,
            packages: &[String],
        ) -> HashMap<String, String> {
            let mut found = HashMap::new();
            for batch in packages.chunks(MAX_BATCH) {
                let path = format!("/titles/batch/decoration/{IMAGE_FIELDS}");
                let request = self
                    .http
                    .post(self.endpoints.url(SERVICE, &path))
                    .json(&json!({ "pfns": batch, "windowsPhoneProductIds": [] }));
                let request = self.with_headers(token, request);
                let answer = match self.http.send(SERVICE, request).await {
                    Ok(reply) if reply.status.is_success() => reply.json::<ImageAnswer>().ok(),
                    Ok(reply) => {
                        tracing::info!(
                            status = reply.status.as_u16(),
                            "the title service gave no images"
                        );
                        None
                    }
                    Err(error) => {
                        tracing::info!(%error, "the title service could not be asked for images");
                        None
                    }
                };
                for title in answer.map(|answer| answer.titles).unwrap_or_default() {
                    if let (Some(pfn), Some(url)) = (title.pfn.clone(), art_url(title)) {
                        found.insert(pfn, url);
                    }
                }
            }
            found
        }
    }

    /// The URL of `title`'s art: the first image of the best kind, else its
    /// display image.
    fn art_url(title: ImageTitle) -> Option<String> {
        ART_KINDS
            .iter()
            .find_map(|kind| {
                title
                    .images
                    .iter()
                    .find(|image| image.kind.as_deref() == Some(kind))
                    .and_then(|image| image.url.clone())
            })
            .or(title.display_image)
    }
}

/// The first title's name in an answer, without control characters and
/// cut to its longest length; none when it is empty.
fn name_of(reply: &Reply) -> Option<String> {
    let answer: Answer = reply.json().ok()?;
    clean_name(&answer.titles.into_iter().next()?.name?)
}

/// `name` without control characters, cut to the longest name shown and
/// trimmed; none when nothing is left.
pub(crate) fn clean_name(name: &str) -> Option<String> {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// The language of the user's locale for `Accept-Language`: on Unix that
/// of `LC_ALL`, else `LC_MESSAGES`, else `LANG` (`en_GB.UTF-8` gives
/// `en-GB`); `en-US` otherwise.
fn accept_language(get_env: impl Fn(&str) -> Option<OsString>) -> String {
    if cfg!(windows) {
        return DEFAULT_LANGUAGE.to_owned();
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| get_env(name)?.into_string().ok())
        .find(|value| !value.is_empty())
        .and_then(|value| language_tag(&value))
        .unwrap_or_else(|| DEFAULT_LANGUAGE.to_owned())
}

/// `en_GB.UTF-8@euro` gives `en-GB`; `C` and `POSIX` give none.
fn language_tag(locale: &str) -> Option<String> {
    let base = locale.split(['.', '@']).next()?;
    let mut parts = base.split('_');
    let language = parts.next()?;
    let region = parts.next();
    let letters = |text: &str, len: std::ops::RangeInclusive<usize>| {
        len.contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphabetic())
    };
    if !letters(language, 2..=3) {
        return None;
    }
    Some(match region.filter(|region| letters(region, 2..=2)) {
        Some(region) => format!(
            "{}-{}",
            language.to_ascii_lowercase(),
            region.to_ascii_uppercase()
        ),
        None => language.to_ascii_lowercase(),
    })
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use seriousx_auth::Secret;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_json, header, method, path},
    };

    use super::*;

    const XUID: &str = "2533274800000000";
    const USER_HASH: &str = "1234567890";
    const TOKEN: &str = "web-token";
    const BY_ID_PATH: &str =
        "/users/xuid(2533274800000000)/titles/titleid(1717113201)/decoration/detail";
    const BATCH_PATH: &str = "/titles/batch/decoration/detail";
    const PACKAGE: &str = "Contoso.Game_8wekyb3d8bbwe";

    fn token(xuid: Option<&str>) -> XboxToken {
        XboxToken {
            token: Secret::new(TOKEN.to_owned()).unwrap(),
            user_hash: USER_HASH.to_owned(),
            xuid: xuid.map(str::to_owned),
            not_after: SystemTime::UNIX_EPOCH,
        }
    }

    fn title(package: Option<&str>) -> TitleInfo {
        TitleInfo {
            id: "66591171".to_owned(),
            package: package.map(str::to_owned),
        }
    }

    fn answer(name: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({
            "titles": [{ "titleId": "1717113201", "name": name, "type": "Game" }]
        }))
    }

    async fn hub(server: &MockServer) -> TitleHub {
        TitleHub {
            http: Http::new().unwrap(),
            endpoints: Endpoints::production(),
            language: "en-GB".to_owned(),
        }
        .with_base_url(&server.uri())
        .unwrap()
    }

    #[tokio::test]
    async fn the_name_is_asked_by_title_id_with_the_token_and_the_language() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(BY_ID_PATH))
            .and(header(CONTRACT_HEADER, "2"))
            .and(header("accept-language", "en-GB"))
            .and(header("authorization", "XBL3.0 x=1234567890;web-token"))
            .respond_with(answer("Contoso Racing"))
            .expect(1)
            .mount(&server)
            .await;

        let name = hub(&server)
            .await
            .name(&token(Some(XUID)), &title(None))
            .await;

        assert_eq!(name.as_deref(), Some("Contoso Racing"));
    }

    #[tokio::test]
    async fn when_the_title_id_finds_nothing_the_package_name_is_asked() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(BY_ID_PATH))
            .respond_with(ResponseTemplate::new(404))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(BATCH_PATH))
            .and(body_json(
                json!({ "pfns": [PACKAGE], "windowsPhoneProductIds": [] }),
            ))
            .respond_with(answer("Contoso Racing"))
            .expect(1)
            .mount(&server)
            .await;

        let name = hub(&server)
            .await
            .name(&token(Some(XUID)), &title(Some(PACKAGE)))
            .await;

        assert_eq!(name.as_deref(), Some("Contoso Racing"));
    }

    #[tokio::test]
    async fn without_an_xuid_only_the_package_name_is_asked() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(BATCH_PATH))
            .respond_with(answer("Contoso Racing"))
            .expect(1)
            .mount(&server)
            .await;

        let name = hub(&server)
            .await
            .name(&token(None), &title(Some(PACKAGE)))
            .await;

        assert_eq!(name.as_deref(), Some("Contoso Racing"));
    }

    #[tokio::test]
    async fn when_both_find_nothing_there_is_no_name() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "titles": [] })))
            .mount(&server)
            .await;

        let hub = hub(&server).await;

        assert_eq!(
            hub.name(&token(Some(XUID)), &title(Some(PACKAGE))).await,
            None
        );
        assert_eq!(hub.name(&token(None), &title(None)).await, None);
    }

    #[tokio::test]
    async fn control_characters_are_removed_and_a_long_name_is_cut() {
        let server = MockServer::start().await;
        let long = "x".repeat(150);
        Mock::given(method("GET"))
            .respond_with(answer(&format!("Contoso\n\u{7}Racing{long}")))
            .mount(&server)
            .await;

        let name = hub(&server)
            .await
            .name(&token(Some(XUID)), &title(None))
            .await
            .unwrap();

        assert!(name.starts_with("ContosoRacing"));
        assert_eq!(name.chars().count(), MAX_NAME_CHARS);
    }

    #[test]
    fn the_language_comes_from_the_locale() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| OsString::from(value))
            }
        };

        if cfg!(windows) {
            assert_eq!(accept_language(env(&[("LANG", "de_DE.UTF-8")])), "en-US");
            return;
        }
        assert_eq!(accept_language(env(&[("LANG", "en_GB.UTF-8")])), "en-GB");
        assert_eq!(
            accept_language(env(&[("LC_ALL", "fr_FR@euro"), ("LANG", "en_GB.UTF-8")])),
            "fr-FR"
        );
        assert_eq!(accept_language(env(&[("LANG", "C")])), "en-US");
        assert_eq!(accept_language(env(&[("LANG", "de")])), "de");
        assert_eq!(accept_language(env(&[])), "en-US");
    }

    fn packages(count: usize) -> Vec<String> {
        (0..count)
            .map(|n| format!("Contoso.Game{n}_8wekyb3d8bbwe"))
            .collect()
    }

    #[tokio::test]
    async fn art_is_asked_in_batches_and_the_best_kind_is_taken() {
        let server = MockServer::start().await;
        let all = packages(101);
        Mock::given(method("POST"))
            .and(path("/titles/batch/decoration/image"))
            .and(header(CONTRACT_HEADER, "2"))
            .and(header("authorization", "XBL3.0 x=1234567890;web-token"))
            .and(body_json(json!({ "pfns": all[..100], "windowsPhoneProductIds": [] })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "titles": [
                {
                    "pfn": all[0],
                    "displayImage": "https://store-images.s-microsoft.com/image/display0",
                    "images": [
                        { "url": "https://store-images.s-microsoft.com/image/logo0", "type": "Logo" },
                        { "url": "https://store-images.s-microsoft.com/image/tile0", "type": "Tile" },
                        { "url": "https://store-images.s-microsoft.com/image/box0", "type": "BoxArt" },
                    ]
                },
                {
                    "pfn": all[1],
                    "displayImage": "https://store-images.s-microsoft.com/image/display1",
                    "images": [{ "url": "https://store-images.s-microsoft.com/image/logo1", "type": "Logo" }]
                },
                { "pfn": all[2], "images": [] },
            ]})))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/titles/batch/decoration/image"))
            .and(body_json(json!({ "pfns": [all[100]], "windowsPhoneProductIds": [] })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "titles": [
                {
                    "pfn": all[100],
                    "images": [{ "url": "https://store-images.s-microsoft.com/image/poster100", "type": "Poster" }]
                },
            ]})))
            .expect(1)
            .mount(&server)
            .await;

        let images = hub(&server).await.images(&token(None), &all).await;

        assert_eq!(images.len(), 3);
        assert_eq!(
            images[&all[0]],
            "https://store-images.s-microsoft.com/image/box0"
        );
        assert_eq!(
            images[&all[1]],
            "https://store-images.s-microsoft.com/image/display1"
        );
        assert_eq!(
            images[&all[100]],
            "https://store-images.s-microsoft.com/image/poster100"
        );
    }

    #[tokio::test]
    async fn a_batch_that_is_not_answered_gives_no_art() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;

        let images = hub(&server).await.images(&token(None), &packages(2)).await;

        assert!(images.is_empty());
    }
}
