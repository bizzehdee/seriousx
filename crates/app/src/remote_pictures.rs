//! Small pictures that Xbox Live's image server has: the icons of
//! achievements (#249). They are held in memory only, and fetched when
//! they are about to show, a few at a time.
//!
//! The address of a picture comes from a service's answer, so it is used only
//! when it points at that server's images, always over HTTPS and with no
//! token. Nothing of an address is logged, as it can name the user's games.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use reqwest::Url;
use seriousx_auth::{AuthError, Endpoints, Http, Service};
use tokio::task::JoinSet;

use crate::game_art::{self, Picture};

const SERVICE: Service = Service::XboxLiveImages;
/// The only hosts whose pictures are fetched, both by the first name, as the
/// second has no HTTPS.
const HOSTS: [&str; 2] = ["images-eds-ssl.xboxlive.com", "images-eds.xboxlive.com"];
/// The path of every picture there; its query says which one.
const PATH: &str = "/image";
/// The part of the query that names the picture.
const NAME: &str = "url";
/// The longest name taken.
const MAX_NAME: usize = 2048;
/// The width and height that a picture has to fit in, in pixels: it keeps its
/// shape. The server makes some sizes only, of which this is one, and
/// refuses the others, and `format` with them.
const SIDE: &str = "208";
/// The most pictures fetched at the same time.
const MAX_FETCHES: usize = 4;
/// The most pictures held: at most about 50 MB.
const MAX_HELD: usize = 300;

/// The name of a picture on the image server.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct PictureName(String);

/// The name tells what the user plays, so it is not shown.
impl std::fmt::Debug for PictureName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PictureName")
    }
}

impl PictureName {
    /// The picture at `url`; none when it is not one of the server's.
    pub(crate) fn of(url: &str) -> Option<Self> {
        let url = Url::parse(url).ok()?;
        let usable = matches!(url.scheme(), "https" | "http")
            && url.host_str().is_some_and(|host| HOSTS.contains(&host))
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.path() == PATH;
        let (_, name) = url.query_pairs().find(|(key, _)| key == NAME)?;
        (usable && !name.is_empty() && name.len() <= MAX_NAME).then(|| Self(name.into_owned()))
    }
}

/// The pictures that a screen has drawn, and those that it lacks.
#[derive(Default)]
pub(crate) struct RemotePictures {
    /// None for one that could not be had.
    held: HashMap<PictureName, Option<egui::TextureHandle>>,
    wanted: Vec<PictureName>,
}

impl RemotePictures {
    /// The picture `name`, when it is here; else it is wanted.
    pub(crate) fn get(&mut self, name: &PictureName) -> Option<egui::TextureHandle> {
        match self.held.get(name) {
            Some(held) => held.clone(),
            None => {
                self.wanted.push(name.clone());
                None
            }
        }
    }

    /// Before the first picture of a frame.
    pub(crate) fn start_frame(&mut self) {
        self.wanted.clear();
    }

    /// The pictures that the last frame lacked.
    pub(crate) fn take_wanted(&mut self) -> Vec<PictureName> {
        std::mem::take(&mut self.wanted)
    }

    /// Holds what was fetched.
    pub(crate) fn fetched(
        &mut self,
        context: &egui::Context,
        name: PictureName,
        picture: Option<Picture>,
    ) {
        if self.held.len() >= MAX_HELD {
            // Those that show are fetched again.
            self.held.clear();
        }
        let texture = picture.map(|picture| {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [picture.width as usize, picture.height as usize],
                &picture.rgba,
            );
            context.load_texture("remote picture", image, egui::TextureOptions::LINEAR)
        });
        self.held.insert(name, texture);
    }

    /// Forgets every picture.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Fetches pictures from the image server.
pub(crate) struct PictureFetch {
    http: Arc<Http>,
    endpoints: Endpoints,
    running: JoinSet<(PictureName, Option<Picture>)>,
    /// Those being fetched.
    asked: HashSet<PictureName>,
}

impl PictureFetch {
    /// A client for the production server.
    pub(crate) fn new() -> Result<Self, AuthError> {
        Ok(Self {
            http: Arc::new(Http::new()?),
            endpoints: Endpoints::production(),
            running: JoinSet::new(),
            asked: HashSet::new(),
        })
    }

    /// Starts to fetch the first of `wanted`, as far as fetches are free.
    /// The rest is not kept: by the time one is free, others may show.
    pub(crate) fn want(&mut self, wanted: Vec<PictureName>) {
        for name in wanted {
            if self.running.len() >= MAX_FETCHES {
                return;
            }
            if !self.asked.insert(name.clone()) {
                continue;
            }
            let mut url = self.endpoints.url(SERVICE, PATH);
            url.query_pairs_mut()
                .append_pair(NAME, &name.0)
                .append_pair("w", SIDE)
                .append_pair("h", SIDE);
            let http = Arc::clone(&self.http);
            self.running.spawn(async move {
                let picture = fetch(&http, url).await;
                (name, picture)
            });
        }
    }

    /// The next picture whose fetch ends, had or not. Never, while none
    /// runs.
    pub(crate) async fn next(&mut self) -> (PictureName, Option<Picture>) {
        loop {
            match self.running.join_next().await {
                Some(Ok((name, picture))) => {
                    self.asked.remove(&name);
                    return (name, picture);
                }
                Some(Err(_)) => {}
                None => std::future::pending().await,
            }
        }
    }

    /// Stops every fetch.
    pub(crate) fn forget(&mut self) {
        self.running = JoinSet::new();
        self.asked.clear();
    }
}

async fn fetch(http: &Http, url: Url) -> Option<Picture> {
    match http.send(SERVICE, http.get(url)).await {
        Ok(reply) if reply.status.is_success() => game_art::decode(reply.body()),
        Ok(reply) => {
            tracing::info!(
                status = reply.status.as_u16(),
                "the image server gave no picture"
            );
            None
        }
        Err(error) => {
            tracing::info!(%error, "the image server could not be asked");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path, query_param},
    };

    use super::*;

    const URL: &str = "https://images-eds-ssl.xboxlive.com/image?url=a.b_c--&background=1";

    #[test]
    fn only_the_servers_own_pictures_have_a_name() {
        assert_eq!(PictureName::of(URL), Some(PictureName("a.b_c--".into())));
        assert!(PictureName::of("http://images-eds.xboxlive.com/image?url=x").is_some());
        for refused in [
            "https://images-eds-ssl.xboxlive.com.example.test/image?url=x",
            "https://user@images-eds-ssl.xboxlive.com/image?url=x",
            "https://images-eds-ssl.xboxlive.com:8443/image?url=x",
            "https://images-eds-ssl.xboxlive.com/other?url=x",
            "https://images-eds-ssl.xboxlive.com/image?url=",
            "https://images-eds-ssl.xboxlive.com/image",
            "ftp://images-eds-ssl.xboxlive.com/image?url=x",
            "not a url",
        ] {
            assert_eq!(PictureName::of(refused), None, "{refused}");
        }
    }

    #[tokio::test]
    async fn a_picture_is_fetched_small_without_a_token_and_then_held() {
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 1, 1);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[1, 2, 3]).unwrap();
        writer.finish().unwrap();
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(PATH))
            .and(query_param("url", "a.b_c--"))
            .and(query_param("w", SIDE))
            .and(query_param("h", SIDE))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(png))
            .expect(1)
            .mount(&server)
            .await;
        let mut fetch = PictureFetch::new().unwrap();
        fetch.endpoints = fetch
            .endpoints
            .with_base_url(SERVICE, &server.uri())
            .unwrap();
        let context = egui::Context::default();
        let mut pictures = RemotePictures::default();
        let (good, bad) = (
            PictureName::of(URL).unwrap(),
            PictureName("missing".to_owned()),
        );

        assert!(pictures.get(&good).is_none() && pictures.get(&bad).is_none());
        let wanted = pictures.take_wanted();
        fetch.want(wanted.clone());
        fetch.want(wanted);
        for _ in 0..2 {
            let (name, picture) = fetch.next().await;
            pictures.fetched(&context, name, picture);
        }
        assert!(pictures.get(&good).is_some());
        assert!(pictures.get(&bad).is_none());
        assert_eq!(
            pictures.take_wanted(),
            [],
            "one that failed is not asked again"
        );
        let requests = server.received_requests().await.unwrap();
        assert!(
            requests
                .iter()
                .all(|r| !r.headers.contains_key("authorization"))
        );
    }
}
