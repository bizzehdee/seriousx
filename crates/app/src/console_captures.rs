//! The screenshots and clips that the user's consoles uploaded to Xbox Live,
//! and saving one on this computer (#266,
//! [record](../../../docs/decisions/console-captures.md)).
//!
//! The address of a file lets anyone read it, so none is logged or kept: the
//! list is asked for again before a download. What the user captured is not
//! logged either.

use std::{
    collections::HashSet,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

use reqwest::Url;
use serde::Deserialize;
use serde_json::json;
use seriousx_auth::{DownloadError, Http, Service, XboxToken};

use crate::{
    captures::{self, Kind},
    recording, text, title_hub,
    xbox_api::{ApiError, Target, XboxApi},
};

const SERVICE: Service = Service::XboxMediaHub;
const CONTRACT: &str = "3";
/// How many entries are asked for at a time.
const PAGE: usize = 100;
/// The most pages asked for.
const MAX_PAGES: usize = 20;
/// The largest answer read: a page at about 5 KB an entry, with room for a
/// service that sends more than was asked for.
const LIMIT: usize = 16 * 1024 * 1024;
/// The largest file saved.
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024 * 1024;
/// The largest picture of a capture read.
const MAX_PICTURE_BYTES: usize = 4 * 1024 * 1024;
/// The end of the hosts of the files and their pictures.
const HOSTS: &str = ".media.xboxlive.com";

/// The address of a picture or a file.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Address(Url);

/// An address is not shown, so that none reaches the log.
impl std::fmt::Debug for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Address")
    }
}

impl Address {
    /// The address `uri`; none when it is not one of Xbox Live's hosts for
    /// captures of `kind`.
    fn of(uri: &str, kind: Kind) -> Option<Self> {
        let url = Url::parse(uri).ok()?;
        let start = if kind.is_picture() {
            "screenshotscontent-"
        } else {
            "gameclipscontent-"
        };
        let number = url.host_str()?.strip_prefix(start)?.strip_suffix(HOSTS)?;
        let usable = url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && !number.is_empty()
            && number.bytes().all(|byte| byte.is_ascii_alphanumeric());
        usable.then_some(Self(url))
    }
}

/// A capture on Xbox Live, as the tab shows it.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct ConsoleCapture {
    pub(crate) id: String,
    pub(crate) kind: Kind,
    pub(crate) game: Option<String>,
    /// `YYYYMMDD-HHMMSS` in UTC.
    pub(crate) stamp: String,
    pub(crate) bytes: Option<u64>,
    /// How long a clip is.
    pub(crate) seconds: Option<u32>,
    pub(crate) picture: Option<Address>,
}

/// A capture tells what the user plays, so it is not shown.
impl std::fmt::Debug for ConsoleCapture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConsoleCapture")
    }
}

impl ConsoleCapture {
    /// The name of its file on this computer. Consoles were seen to have two
    /// captures of the same second, so it has a part of the ID.
    pub(crate) fn file_name(&self) -> String {
        let tag = captures::tag_of(&self.id).unwrap_or_default();
        captures::name_of(self.kind, &format!("{}-{tag}", self.stamp))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    #[serde(default)]
    values: Vec<Entry>,
    continuation_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    content_id: Option<String>,
    title_name: Option<String>,
    capture_date: Option<String>,
    upload_date: Option<String>,
    duration_in_seconds: Option<u32>,
    #[serde(default)]
    content_segments: Vec<Segment>,
    #[serde(default)]
    content_locators: Vec<Locator>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Segment {
    record_date: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Locator {
    locator_type: Option<String>,
    file_size: Option<u64>,
    uri: Option<String>,
}

impl Entry {
    fn locator(&self, wanted: &str) -> Option<&Locator> {
        let mut locators = self.content_locators.iter();
        locators.find(|locator| locator.locator_type.as_deref() == Some(wanted))
    }

    /// None for one without an ID, a day or a file.
    fn capture(&self, kind: Kind) -> Option<ConsoleCapture> {
        let recorded = self.content_segments.first();
        let taken = self
            .capture_date
            .as_deref()
            .or_else(|| recorded?.record_date.as_deref())
            .or(self.upload_date.as_deref())?;
        let file = self.locator("Download")?;
        let picture = self.locator("Thumbnail_Small");
        let id = self.content_id.clone()?;
        // Its file needs a name.
        captures::tag_of(&id)?;
        Some(ConsoleCapture {
            id,
            kind,
            game: self.title_name.as_deref().and_then(title_hub::clean_name),
            stamp: stamp(taken)?,
            bytes: file.file_size,
            seconds: self.duration_in_seconds,
            picture: picture.and_then(|picture| Address::of(picture.uri.as_deref()?, kind)),
        })
    }
}

/// The time `2026-12-26T14:03:12Z`, with any fraction, as in a file's name.
fn stamp(time: &str) -> Option<String> {
    let (day, rest) = time.split_once('T')?;
    let clock = rest.get(..8)?;
    let stamp = format!("{}-{}", day.replace('-', ""), clock.replace(':', ""));
    captures::is_stamp(&stamp).then_some(stamp)
}

/// Asks for every capture of `kind`. The service was seen to ignore `max`
/// and `skip`, and to give everything at once; it may give a token for more.
async fn entries(api: &XboxApi, token: &XboxToken, kind: Kind) -> Result<Vec<Entry>, ApiError> {
    let xuid = token.xuid.as_deref().ok_or(ApiError::NoToken)?;
    let path = if kind.is_picture() {
        "/screenshots/search"
    } else {
        "/gameclips/search"
    };
    let target = Target {
        service: SERVICE,
        contract: CONTRACT,
        path,
        query: &[],
        limit: LIMIT,
    };
    let mut found: Vec<Entry> = Vec::new();
    let mut known = HashSet::new();
    let mut next: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let mut body = json!({
            "query": format!("OwnerXuid eq {xuid}"),
            "max": PAGE,
            "skip": found.len(),
        });
        if let Some(next) = &next {
            body["continuationToken"] = json!(next);
        }
        let page: Page = api
            .post(token, text::language().tag(), &target, &body)
            .await?;
        let full = page.values.len() >= PAGE;
        let before = found.len();
        for entry in page.values {
            if known.insert(entry.content_id.clone()) {
                found.push(entry);
            }
        }
        next = page.continuation_token.filter(|next| !next.is_empty());
        if found.len() == before || (next.is_none() && !full) {
            break;
        }
    }
    Ok(found)
}

/// Asks for the user's captures, the newest first.
pub(crate) async fn list(
    api: &XboxApi,
    token: &XboxToken,
) -> Result<Vec<ConsoleCapture>, ApiError> {
    let of = async |kind| {
        let entries = entries(api, token, kind).await?;
        Ok(entries.into_iter().filter_map(move |one| one.capture(kind)))
    };
    let (pictures, clips) = tokio::join!(of(Kind::ConsoleScreenshot), of(Kind::ConsoleClip));
    let mut found: Vec<ConsoleCapture> = pictures?.chain(clips?).collect();
    found.sort_by(|a, b| b.stamp.cmp(&a.stamp).then_with(|| a.id.cmp(&b.id)));
    Ok(found)
}

/// The small picture at `address`, as it came.
pub(crate) async fn picture(http: &Http, address: Address) -> Option<Vec<u8>> {
    let request = http.get(address.0);
    match http.send_up_to(SERVICE, request, MAX_PICTURE_BYTES).await {
        Ok(reply) if reply.status.is_success() => Some(reply.body().to_vec()),
        Ok(reply) => {
            tracing::info!(status = reply.status.as_u16(), "no picture of a capture");
            None
        }
        Err(error) => {
            tracing::info!(%error, "no picture of a capture");
            None
        }
    }
}

/// Why a capture was not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SaveError {
    NoToken,
    /// Xbox Live has it no more, or no file of it.
    Gone,
    /// It did not arrive, or not whole.
    NotDownloaded,
    /// The file could not be made or written, for this reason.
    File(&'static str),
}

impl SaveError {
    pub(crate) fn line(self) -> &'static str {
        match self {
            Self::NoToken => text::captures_no_token(),
            Self::Gone => text::captures_gone(),
            Self::NotDownloaded => text::captures_not_downloaded(),
            Self::File(why) => why,
        }
    }
}

/// Saves `capture` in `folder`, and tells `progress` each percent of it.
pub(crate) async fn save(
    api: &XboxApi,
    http: &Http,
    token: &XboxToken,
    capture: &ConsoleCapture,
    folder: &Path,
    progress: impl FnMut(u8),
) -> Result<(), SaveError> {
    let entries = entries(api, token, capture.kind)
        .await
        .map_err(|_| SaveError::NotDownloaded)?;
    let (address, bytes) = file_of(&entries, capture).ok_or(SaveError::Gone)?;
    let path = folder.join(capture.file_name());
    download(http, address, bytes, &path, progress).await
}

/// The address and the size of the file of `capture`.
fn file_of(entries: &[Entry], capture: &ConsoleCapture) -> Option<(Address, u64)> {
    let mut entries = entries.iter();
    let entry = entries.find(|entry| entry.content_id.as_ref() == Some(&capture.id))?;
    let file = entry.locator("Download")?;
    let address = Address::of(file.uri.as_deref()?, capture.kind)?;
    let bytes = file.file_size.filter(|bytes| *bytes <= MAX_FILE_BYTES)?;
    Some((address, bytes))
}

/// A file while it is not whole. It goes when this does.
struct PartFile(PathBuf);

impl Drop for PartFile {
    fn drop(&mut self) {
        // It was renamed when it was whole.
        let _ = fs::remove_file(&self.0);
    }
}

impl PartFile {
    /// Makes the file for `path` beside it, in place of one that an earlier
    /// run left.
    fn new(path: &Path) -> std::io::Result<(Self, File)> {
        if fs::symlink_metadata(path).is_ok() {
            return Err(std::io::ErrorKind::AlreadyExists.into());
        }
        let mut name = path.file_name().unwrap_or_default().to_owned();
        name.push(".part");
        let part = path.with_file_name(name);
        let _ = fs::remove_file(&part);
        let file = recording::create(&part)?;
        Ok((Self(part), file))
    }
}

async fn download(
    http: &Http,
    address: Address,
    bytes: u64,
    path: &Path,
    mut progress: impl FnMut(u8),
) -> Result<(), SaveError> {
    let not_made = |error: std::io::Error| {
        tracing::info!(kind = ?error.kind(), "a capture's file was not made");
        SaveError::File(recording::create_failure(&error))
    };
    let (part, mut file) = PartFile::new(path).map_err(not_made)?;
    let mut done = 0u64;
    let mut told = None;
    let take = |chunk: &[u8]| {
        file.write_all(chunk)?;
        done += chunk.len() as u64;
        let percent = (done.saturating_mul(100) / bytes.max(1)).min(100) as u8;
        if told != Some(percent) {
            told = Some(percent);
            progress(percent);
        }
        Ok(())
    };
    let result = http
        .download(SERVICE, http.get(address.0), bytes, take)
        .await;
    result.map_err(|error| {
        tracing::info!(%error, "a capture was not downloaded");
        match error {
            DownloadError::Write(_) => SaveError::File(text::file_not_written()),
            DownloadError::Http(_) | DownloadError::Size => SaveError::NotDownloaded,
        }
    })?;
    file.sync_all()
        .and_then(|()| fs::rename(&part.0, path))
        .map_err(|_| SaveError::File(text::file_not_written()))?;
    tracing::info!("a capture was saved from Xbox Live");
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::Value;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_partial_json, header, method, path},
    };

    use super::*;
    use crate::{captures::tests::folder, xbox_api::tests::token};

    /// A made-up capture.
    pub(crate) fn capture(kind: Kind, game: &str, stamp: &str) -> ConsoleCapture {
        let clip = !kind.is_picture();
        ConsoleCapture {
            id: stamp.to_owned(),
            kind,
            game: Some(game.to_owned()),
            stamp: stamp.to_owned(),
            bytes: Some(if clip { 21_400_000 } else { 1_100_000 }),
            seconds: clip.then_some(28),
            picture: Address::of("https://screenshotscontent-t1.media.xboxlive.com/x", kind),
        }
    }

    fn entry(id: &str, kind: &str) -> Value {
        json!({
            "contentId": id, "titleName": "Contoso\nRacing", "captureDate": "2026-12-26T14:03:12Z",
            "contentLocators": [
                { "locatorType": "Thumbnail_Small", "uri": format!("https://{kind}content-t2.media.xboxlive.com/s") },
                { "locatorType": "Download_HDR", "fileSize": 1, "uri": "https://example.test/hdr" },
                { "locatorType": "Download", "fileSize": 5000, "uri": format!("https://{kind}content-d2.media.xboxlive.com/f?sig=1") },
            ],
        })
    }

    async fn api_with(
        pictures: ResponseTemplate,
        clips: ResponseTemplate,
    ) -> (MockServer, XboxApi) {
        let server = MockServer::start().await;
        for (at, answer) in [
            ("/screenshots/search", pictures),
            ("/gameclips/search", clips),
        ] {
            Mock::given(method("POST"))
                .and(path(at))
                .and(header("x-xbl-contract-version", "3"))
                .respond_with(answer)
                .mount(&server)
                .await;
        }
        let api = XboxApi::new()
            .unwrap()
            .with_base_url(&[SERVICE], &server.uri());
        (server, api)
    }

    fn values(values: &[Value]) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({ "values": values }))
    }

    #[tokio::test]
    async fn both_kinds_are_listed_the_newest_first() {
        let mut clip = entry("clip", "gameclips");
        clip["captureDate"] = Value::Null;
        clip["contentSegments"] = json!([{ "recordDate": "2026-12-27T01:02:03Z" }]);
        clip["uploadDate"] = json!("2026-12-28T00:00:00.1234567Z");
        clip["durationInSeconds"] = json!(28);
        let mut uploaded = entry("uploaded", "gameclips");
        uploaded["captureDate"] = Value::Null;
        uploaded["uploadDate"] = json!("2026-12-25T00:00:00.1234567Z");
        uploaded["titleName"] = Value::Null;
        let mut undated = entry("undated", "gameclips");
        undated["captureDate"] = json!("../../etc");
        let mut no_file = entry("no file", "screenshots");
        no_file["contentLocators"] = json!([]);
        let pictures = values(&[entry("picture", "screenshots"), no_file, json!({})]);
        let (_server, api) = api_with(pictures, values(&[clip, uploaded, undated])).await;

        let found = list(&api, &token()).await.unwrap();

        let names: Vec<_> = found.iter().map(ConsoleCapture::file_name).collect();
        assert_eq!(
            names,
            [
                "seriousx-console-20261227-010203-clip.mp4",
                "seriousx-console-20261226-140312-picture.png",
                "seriousx-console-20261225-000000-uploaded.mp4",
            ]
        );
        assert_eq!(found[0].seconds, Some(28));
        assert_eq!(found[1].game.as_deref(), Some("ContosoRacing"));
        assert_eq!(found[1].bytes, Some(5000));
        assert!(found[1].picture.is_some() && found[2].game.is_none());
        let shown = format!("{:?} {:?}", found[1], found[1].picture);
        assert_eq!(shown, "ConsoleCapture Some(Address)");
    }

    #[tokio::test]
    async fn more_pages_come_by_a_token_or_by_skipping() {
        let page = |from: usize| -> Vec<Value> {
            let ids = from..from + PAGE;
            ids.map(|id| entry(&id.to_string(), "screenshots"))
                .collect()
        };
        for by_token in [true, false] {
            let server = MockServer::start().await;
            let mut first = json!({ "values": page(0) });
            let wanted = if by_token {
                first["continuationToken"] = json!("more");
                json!({ "continuationToken": "more" })
            } else {
                json!({ "skip": PAGE })
            };
            Mock::given(body_partial_json(wanted))
                .respond_with(values(&page(PAGE)[..5]))
                .expect(1)
                .mount(&server)
                .await;
            Mock::given(body_partial_json(json!({ "skip": 0 })))
                .respond_with(ResponseTemplate::new(200).set_body_json(first))
                .expect(1)
                .mount(&server)
                .await;
            let api = XboxApi::new().unwrap();
            let api = api.with_base_url(&[SERVICE], &server.uri());
            let found = entries(&api, &token(), Kind::ConsoleScreenshot).await;
            assert_eq!(found.unwrap().len(), PAGE + 5, "{by_token}");
        }

        // One that ignores what is skipped is asked only once more.
        let (server, api) = api_with(values(&page(0)), values(&[])).await;
        let found = entries(&api, &token(), Kind::ConsoleScreenshot).await;
        assert_eq!(found.unwrap().len(), PAGE);
        assert_eq!(server.received_requests().await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn no_captures_and_a_refusal_are_told_apart() {
        let (_server, api) = api_with(values(&[]), values(&[])).await;
        assert_eq!(list(&api, &token()).await, Ok(Vec::new()));
        let (_server, api) = api_with(values(&[]), ResponseTemplate::new(403)).await;
        assert_eq!(list(&api, &token()).await, Err(ApiError::Refused));
    }

    #[test]
    fn two_captures_of_one_second_have_two_names_and_none_leaves_the_folder() {
        let name = |id: &str| {
            let mut one = capture(Kind::ConsoleClip, "Contoso", "20261226-140312");
            one.id = id.to_owned();
            one.file_name()
        };
        let one = name("1a2b3c4d-0000-0000-0000-000000000000");
        assert_eq!(one, "seriousx-console-20261226-140312-1a2b3c4d.mp4");
        assert_ne!(one, name("1a2b3c4e-0000-0000-0000-000000000000"));
        let odd = name("../../é/x");
        assert_eq!(odd, "seriousx-console-20261226-140312-x.mp4");
        assert_eq!(captures::tag_of("../é"), None);
    }

    #[test]
    fn only_the_hosts_for_captures_have_an_address() {
        let of = |uri: &str| Address::of(uri, Kind::ConsoleClip).is_some();
        assert!(of(
            "https://gameclipscontent-d3023.media.xboxlive.com/a?sig=1"
        ));
        for refused in [
            "http://gameclipscontent-d3023.media.xboxlive.com/a",
            "https://gameclipscontent-d3023.media.xboxlive.com:8443/a",
            "https://user@gameclipscontent-d3023.media.xboxlive.com/a",
            "https://gameclipscontent-d3023.media.xboxlive.com.example.test/a",
            "https://gameclipscontent-a.example.test/.media.xboxlive.com",
            "https://gameclipscontent-x.y.media.xboxlive.com/a",
            "https://screenshotscontent-d3023.media.xboxlive.com/a",
            "https://gameclipscontent-.media.xboxlive.com/a",
            "file:///etc/passwd",
            "not an address",
        ] {
            assert!(!of(refused), "{refused}");
        }
    }

    #[test]
    fn the_file_is_that_of_the_capture_and_never_the_hdr_one() {
        let kind = Kind::ConsoleScreenshot;
        let read = |value: Value| serde_json::from_value::<Entry>(value).unwrap();
        let entries = [read(entry("one", "screenshots"))];
        let mut wanted = entries[0].capture(kind).unwrap();
        let (address, bytes) = file_of(&entries, &wanted).unwrap();
        assert_eq!((address.0.path(), bytes), ("/f", 5000));
        wanted.id = "other".to_owned();
        assert!(file_of(&entries, &wanted).is_none());
        wanted.id = "one".to_owned();
        for (key, wrong) in [
            ("fileSize", json!(MAX_FILE_BYTES + 1)),
            ("uri", json!("https://example.test/f")),
        ] {
            let mut value = entry("one", "screenshots");
            value["contentLocators"][2][key] = wrong;
            assert!(file_of(&[read(value)], &wanted).is_none(), "{key}");
        }
    }

    #[tokio::test]
    async fn a_file_is_there_only_when_it_is_whole() {
        let server = MockServer::start().await;
        Mock::given(path("/f"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7; 5000]))
            .mount(&server)
            .await;
        let http = Http::new().unwrap();
        let folder = folder("console");
        let path = folder.join("seriousx-console-20261226-140312.png");
        let at = |path: &str| Address(Url::parse(&format!("{}{path}", server.uri())).unwrap());
        let files = || fs::read_dir(&folder).unwrap().count();

        for (from, bytes) in [("/f", 5001), ("/f", 4999), ("/none", 5000)] {
            let result = download(&http, at(from), bytes, &path, |_| ()).await;
            assert_eq!(result, Err(SaveError::NotDownloaded), "{from} {bytes}");
            assert_eq!(files(), 0, "nothing is left of it");
        }

        // What a run that was killed left does not matter.
        fs::write(
            folder.join("seriousx-console-20261226-140312.png.part"),
            "x",
        )
        .unwrap();
        let mut told = Vec::new();
        let result = download(&http, at("/f"), 5000, &path, |percent| told.push(percent)).await;
        assert_eq!(result, Ok(()));
        assert_eq!(told.last(), Some(&100));
        assert_eq!((fs::read(&path).unwrap(), files()), (vec![7; 5000], 1));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }

        let again = download(&http, at("/f"), 5000, &path, |_| ()).await;
        assert_eq!(again, Err(SaveError::File(text::file_exists())));
        let nowhere = folder.join("none").join("a.png");
        let result = download(&http, at("/f"), 5000, &nowhere, |_| ()).await;
        assert_eq!(result, Err(SaveError::File(text::file_no_folder())));
        fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn a_download_that_is_stopped_leaves_nothing() {
        let server = MockServer::start().await;
        let slow = ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(20));
        Mock::given(path("/f"))
            .respond_with(slow)
            .mount(&server)
            .await;
        let http = Http::new().unwrap();
        let folder = folder("stopped");
        let path = folder.join("seriousx-console-20261226-140312.mp4");
        let address = Address(Url::parse(&format!("{}/f", server.uri())).unwrap());
        let running = download(&http, address, 5000, &path, |_| ());
        let limit = std::time::Duration::from_millis(200);
        assert!(tokio::time::timeout(limit, running).await.is_err());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        fs::remove_dir_all(folder).unwrap();
    }
}
