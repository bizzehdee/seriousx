//! The art of the library's games (#212,
//! [record](../../../docs/decisions/library.md)): fetched from Microsoft's
//! store image server, as a small PNG, and kept in the library's folder.
//!
//! An art URL comes from the answer of TitleHub, or of the store catalogue
//! for a game that TitleHub has none for (#240), so it is used only when it
//! points at the image server's images, and the request is always made
//! over HTTPS with the client's own query and no token. Nothing of a URL
//! or a picture is logged beyond counts.

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Cursor,
};

use reqwest::Url;
use seriousx_auth::{AuthError, Endpoints, Http, Service, XboxToken};

use crate::{
    console_library::Game, library_store::LibraryStore, store_catalog::StoreCatalog,
    title_hub::TitleHub,
};

const SERVICE: Service = Service::XboxStoreImages;
/// The only host whose art is fetched.
const IMAGE_HOST: &str = "store-images.s-microsoft.com";
/// The start of the path of every image on it.
const IMAGE_PATH: &str = "/image/";
/// The query that asks for a PNG the size of a tile.
const QUERY: &str = "w=300&h=300&format=png";
/// The largest width or height of a picture decoded.
const MAX_SIDE: u32 = 1024;
/// The most memory the decoder may take, in bytes: a picture of the
/// largest size, as RGBA, with room.
const DECODE_LIMIT: usize = 8 * 1024 * 1024;

/// A decoded picture: 8-bit RGBA, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picture {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Vec<u8>,
}

/// Fetches art from the image server.
pub(crate) struct GameArt {
    http: Http,
    endpoints: Endpoints,
}

impl GameArt {
    /// A client for the production server.
    pub(crate) fn new() -> Result<Self, AuthError> {
        Ok(Self {
            http: Http::new()?,
            endpoints: Endpoints::production(),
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

    /// The PNG at the image server's `path`, at the size of a tile; none
    /// when it cannot be fetched or is not a PNG the client decodes.
    pub(crate) async fn fetch(&self, path: &str) -> Option<Vec<u8>> {
        let mut url = self.endpoints.url(SERVICE, path);
        url.set_query(Some(QUERY));
        let reply = match self.http.send(SERVICE, self.http.get(url)).await {
            Ok(reply) if reply.status.is_success() => reply,
            Ok(reply) => {
                tracing::info!(
                    status = reply.status.as_u16(),
                    "the image server gave no art"
                );
                return None;
            }
            Err(error) => {
                tracing::info!(%error, "the image server could not be asked");
                return None;
            }
        };
        let body = reply.body().to_vec();
        decode(&body).map(|_| body)
    }
}

/// The path on the image server of the art at `url`, which may come without
/// a scheme; none when `url` is not one of the image server's images.
pub(crate) fn image_path(url: &str) -> Option<String> {
    let url = match url.strip_prefix("//") {
        Some(rest) => Url::parse(&format!("https://{rest}")),
        None => Url::parse(url),
    }
    .ok()?;
    let usable = matches!(url.scheme(), "https" | "http")
        && url.host_str() == Some(IMAGE_HOST)
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path().starts_with(IMAGE_PATH)
        && url.path().len() > IMAGE_PATH.len();
    usable.then(|| url.path().to_owned())
}

/// `png` decoded as 8-bit RGBA; none when it is not a PNG, or is wider or
/// taller than the largest side.
pub(crate) fn decode(png: &[u8]) -> Option<Picture> {
    let mut decoder = png::Decoder::new_with_limits(
        Cursor::new(png),
        png::Limits {
            bytes: DECODE_LIMIT,
        },
    );
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width > MAX_SIDE || height > MAX_SIDE {
        return None;
    }
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buffer).ok()?;
    buffer.truncate(frame.buffer_size());
    let rgba = match frame.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, u8::MAX])
            .collect(),
        png::ColorType::GrayscaleAlpha => buffer
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        png::ColorType::Grayscale => buffer.iter().flat_map(|&g| [g, g, g, u8::MAX]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some(Picture {
        width: frame.width,
        height: frame.height,
        rgba,
    })
}

/// Fetches and keeps the art of each of `games` that has none kept, and
/// deletes the art of games no longer kept for any console. The store
/// catalogue is asked only for the games that TitleHub gave none for. Gives how
/// many pictures were kept. A failure leaves that game with no art.
pub(crate) async fn update_art(
    store: &LibraryStore,
    title_hub: &TitleHub,
    catalog: &StoreCatalog,
    art: &GameArt,
    token: &XboxToken,
    games: &[Game],
) -> usize {
    let missing: Vec<&Game> = games
        .iter()
        .filter(|game| {
            store
                .art_path(&game.product_id)
                .is_some_and(|path| !path.exists())
        })
        .collect();
    let mut kept = 0;
    if !missing.is_empty() {
        let packages: Vec<String> = missing
            .iter()
            .filter_map(|game| game.package.clone())
            .collect();
        let by_package = title_hub.images(token, &packages).await;
        let mut paths: HashMap<&str, String> = missing
            .iter()
            .filter_map(|game| {
                let url = by_package.get(game.package.as_ref()?)?;
                Some((game.product_id.as_str(), image_path(url)?))
            })
            .collect();
        let without: Vec<&str> = missing
            .iter()
            .map(|game| game.product_id.as_str())
            .filter(|id| !paths.contains_key(id))
            .collect();
        let by_product = catalog.images(&without).await;
        for id in without {
            if let Some(path) = by_product.get(id).and_then(|url| image_path(url)) {
                paths.insert(id, path);
            }
        }
        for game in missing {
            let Some(path) = paths.get(game.product_id.as_str()) else {
                continue;
            };
            let Some(png) = art.fetch(path).await else {
                continue;
            };
            match store.save_art(&game.product_id, &png) {
                Ok(()) => kept += 1,
                Err(error) => tracing::info!(kind = ?error.kind(), "art could not be kept"),
            }
        }
    }
    remove_unlisted_art(store);
    tracing::info!(kept, "the library's art was updated");
    kept
}

/// Deletes the art of every game that no console's list keeps.
fn remove_unlisted_art(store: &LibraryStore) {
    let listed: HashSet<String> = store.product_ids().into_iter().collect();
    let Ok(entries) = fs::read_dir(store.art_folder()) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let keep = name
            .to_str()
            .and_then(|name| name.strip_suffix(".png"))
            .is_some_and(|id| listed.contains(id));
        if !keep {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path, query_param},
    };

    use super::*;

    /// A PNG of `width` by `height` pixels of `color` and `channels`.
    fn png_of(width: u32, height: u32, color: png::ColorType, channels: usize) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let pixels = vec![200u8; width as usize * height as usize * channels];
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        out
    }

    #[test]
    fn only_the_image_servers_images_are_used() {
        assert_eq!(
            image_path("http://store-images.s-microsoft.com/image/apps.1.2.3").as_deref(),
            Some("/image/apps.1.2.3")
        );
        assert_eq!(
            image_path("https://store-images.s-microsoft.com/image/apps.1?w=99").as_deref(),
            Some("/image/apps.1")
        );
        for url in [
            "https://example.com/image/apps.1",
            "https://store-images.s-microsoft.com.example.com/image/apps.1",
            "https://store-images.s-microsoft.com:8443/image/apps.1",
            "https://user@store-images.s-microsoft.com/image/apps.1",
            "https://store-images.s-microsoft.com/other/apps.1",
            "https://store-images.s-microsoft.com/image/",
            "ftp://store-images.s-microsoft.com/image/apps.1",
            "not a url",
        ] {
            assert_eq!(image_path(url), None, "{url}");
        }
    }

    #[test]
    fn a_png_of_any_colour_type_is_decoded_as_rgba() {
        let rgba = decode(&png_of(3, 2, png::ColorType::Rgba, 4)).unwrap();
        assert_eq!((rgba.width, rgba.height, rgba.rgba.len()), (3, 2, 24));

        let rgb = decode(&png_of(2, 2, png::ColorType::Rgb, 3)).unwrap();
        assert_eq!(&rgb.rgba[..4], [200, 200, 200, 255]);

        let gray = decode(&png_of(1, 1, png::ColorType::Grayscale, 1)).unwrap();
        assert_eq!(gray.rgba, [200, 200, 200, 255]);
    }

    #[test]
    fn a_picture_too_large_or_not_a_png_is_refused() {
        assert_eq!(decode(&png_of(1025, 1, png::ColorType::Grayscale, 1)), None);
        assert_eq!(decode(b"\xff\xd8\xff\xe0 a JPEG"), None);
    }

    #[tokio::test]
    async fn art_is_fetched_with_the_clients_query_and_kept() {
        let server = MockServer::start().await;
        let picture = png_of(4, 4, png::ColorType::Rgba, 4);
        Mock::given(method("GET"))
            .and(path("/image/apps.1"))
            .and(query_param("w", "300"))
            .and(query_param("h", "300"))
            .and(query_param("format", "png"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(picture.clone()))
            .expect(1)
            .mount(&server)
            .await;
        let art = GameArt::new()
            .unwrap()
            .with_base_url(&server.uri())
            .unwrap();

        assert_eq!(art.fetch("/image/apps.1").await, Some(picture));
    }

    #[tokio::test]
    async fn a_body_that_is_not_a_png_is_not_kept() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_string("<html>"))
            .mount(&server)
            .await;
        let art = GameArt::new()
            .unwrap()
            .with_base_url(&server.uri())
            .unwrap();

        assert_eq!(art.fetch("/image/apps.1").await, None);
    }

    #[tokio::test]
    async fn missing_art_is_looked_up_fetched_and_kept_once() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/titles/batch/decoration/image"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "titles": [{
                    "pfn": "Contoso.Game_8wekyb3d8bbwe",
                    "images": [{ "url": "http://store-images.s-microsoft.com/image/apps.1", "type": "BoxArt" }]
                }]
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/v7.0/products"))
            .and(query_param("bigIds", "NOHUBART,NOPACKAGE"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "Products": [{
                    "ProductId": "NOHUBART",
                    "LocalizedProperties": [{ "Images": [{
                        "ImagePurpose": "BoxArt",
                        "Uri": "//store-images.s-microsoft.com/image/apps.2"
                    }] }]
                }]
            })))
            .expect(1)
            .mount(&server)
            .await;
        for image in ["/image/apps.1", "/image/apps.2"] {
            Mock::given(method("GET"))
                .and(path(image))
                .respond_with(ResponseTemplate::new(200).set_body_bytes(png_of(
                    2,
                    2,
                    png::ColorType::Rgba,
                    4,
                )))
                .expect(1)
                .mount(&server)
                .await;
        }
        let folder =
            std::env::temp_dir().join(format!("seriousx-game-art-{}-update", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let store = LibraryStore::in_folder(folder.clone());
        let with_art = Game {
            product_id: "WITHART".to_owned(),
            title_id: 1,
            name: "With art".to_owned(),
            last_played: None,
            package: Some("Contoso.Game_8wekyb3d8bbwe".to_owned()),
            size: None,
        };
        let without_package = Game {
            product_id: "NOPACKAGE".to_owned(),
            package: None,
            size: None,
            ..with_art.clone()
        };
        let without_hub_art = Game {
            product_id: "NOHUBART".to_owned(),
            package: Some("Contoso.Other_8wekyb3d8bbwe".to_owned()),
            size: None,
            ..with_art.clone()
        };
        let games = [with_art, without_hub_art, without_package];
        store.save_games("CONSOLE1", &games).unwrap();
        let hub = TitleHub::new()
            .unwrap()
            .with_base_url(&server.uri())
            .unwrap();
        let art = GameArt::new()
            .unwrap()
            .with_base_url(&server.uri())
            .unwrap();
        let catalog = StoreCatalog::new()
            .unwrap()
            .with_base_url(&server.uri())
            .unwrap();
        let token = crate::console_command::tests::token();

        let first = update_art(&store, &hub, &catalog, &art, &token, &games).await;
        let second = update_art(&store, &hub, &catalog, &art, &token, &games[..2]).await;

        assert_eq!((first, second), (2, 0));
        assert!(store.art_path("NOHUBART").unwrap().exists());
        assert!(store.art_path("WITHART").unwrap().exists());
        assert!(!store.art_path("NOPACKAGE").unwrap().exists());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn art_of_games_no_longer_listed_is_deleted() {
        let folder: PathBuf =
            std::env::temp_dir().join(format!("seriousx-game-art-{}-prune", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let store = LibraryStore::in_folder(folder.clone());
        let game = Game {
            product_id: "KEEP".to_owned(),
            title_id: 1,
            name: "Kept".to_owned(),
            last_played: None,
            package: None,
            size: None,
        };
        store.save_games("CONSOLE1", &[game]).unwrap();
        store.save_art("KEEP", b"png").unwrap();
        store.save_art("GONE", b"png").unwrap();

        remove_unlisted_art(&store);

        assert!(store.art_path("KEEP").unwrap().exists());
        assert!(!store.art_path("GONE").unwrap().exists());
        let _ = fs::remove_dir_all(&folder);
    }
}
