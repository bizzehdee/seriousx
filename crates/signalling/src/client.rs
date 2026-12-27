//! The client that sends the requests to the streaming service.
//!
//! The headers and the choice of the address are ported from
//! `xbox-xcloud-player` (see `NOTICE`).

use std::sync::{Arc, Mutex, PoisonError};

use reqwest::{
    StatusCode, Url,
    header::{ACCEPT, CONTENT_TYPE},
};
use serde_json::Value;
use seriousx_auth::{
    CallOutcome, Http, InvalidEndpoint, Offering, Reply, Service, StreamingToken, TokenManager,
    checked_base_url,
};

use crate::{
    device_info::{CLIENT_HEADER, CLIENT_VALUE, DEVICE_INFO_HEADER, StreamResolution},
    error::SignallingError,
};

const JSON: &str = "application/json";

/// Receives the name of an exchange and the raw body of the console's reply.
type ReplyCapture = Box<dyn Fn(&'static str, &[u8]) + Send + Sync>;

/// Sends the requests to the streaming service of the account's consoles, or
/// to that of Xbox Cloud Gaming.
///
/// Every request carries the streaming token, and goes to the region chosen
/// with [`SignallingClient::set_region`], else to the default region that
/// the service named when it issued the token. Each request
/// adds its method in its own module.
pub struct SignallingClient {
    http: Http,
    tokens: Arc<TokenManager>,
    offering: Offering,
    base_url: Option<Url>,
    region: Mutex<Wanted>,
    capture: Option<ReplyCapture>,
    resolution: Mutex<StreamResolution>,
}

/// The region that the requests are to go to (#238).
#[derive(Default)]
struct Wanted {
    /// Its name; none for the service's default.
    name: Option<String>,
    /// Whether the log has said that the service does not offer it.
    warned: bool,
}

/// One request, without the parts that every request shares.
pub(crate) enum Request<'a> {
    Get {
        path: &'a str,
    },
    /// A GET request with a query, whose answer may be up to `limit` bytes.
    List {
        path: &'a str,
        query: Option<&'a str>,
        limit: usize,
    },
    Post {
        path: &'a str,
        body: &'a Value,
    },
    /// A POST request with an empty body.
    PostEmpty {
        path: &'a str,
    },
    Delete {
        path: &'a str,
    },
}

impl SignallingClient {
    /// Creates a client for the account's consoles that takes its tokens
    /// from `tokens`.
    pub fn new(tokens: Arc<TokenManager>) -> Result<Self, SignallingError> {
        Self::for_offering(tokens, Offering::Home)
    }

    /// Creates a client for Xbox Cloud Gaming that takes its tokens from
    /// `tokens` (#234).
    pub fn for_cloud(tokens: Arc<TokenManager>) -> Result<Self, SignallingError> {
        Self::for_offering(tokens, Offering::Cloud)
    }

    fn for_offering(
        tokens: Arc<TokenManager>,
        offering: Offering,
    ) -> Result<Self, SignallingError> {
        Ok(Self {
            http: Http::new()?,
            tokens,
            offering,
            base_url: None,
            region: Mutex::default(),
            capture: None,
            resolution: Mutex::default(),
        })
    }

    /// Asks the service for streams of at most `resolution`, through the
    /// system that every request reports.
    #[must_use]
    pub fn with_resolution(self, resolution: StreamResolution) -> Self {
        self.set_resolution(resolution);
        self
    }

    /// As [`SignallingClient::with_resolution`], for the sessions that start
    /// from now on.
    pub fn set_resolution(&self, resolution: StreamResolution) {
        *self.asked_resolution() = resolution;
    }

    fn asked_resolution(&self) -> std::sync::MutexGuard<'_, StreamResolution> {
        self.resolution
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Sends every request to the region `name`, or with none to the
    /// service's default (#238). A region that the service does not offer
    /// gives the default too.
    #[must_use]
    pub fn with_region(self, name: Option<&str>) -> Self {
        self.set_region(name);
        self
    }

    /// As [`SignallingClient::with_region`]. Not for use during a session,
    /// whose requests have to go to the region that it started in.
    pub fn set_region(&self, name: Option<&str>) {
        *self.wanted() = Wanted {
            name: name.map(str::to_owned),
            warned: false,
        };
    }

    fn wanted(&self) -> std::sync::MutexGuard<'_, Wanted> {
        self.region.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sends every request to `base_url` in place of the region.
    ///
    /// A test uses this for the address of a local server. The URL must be
    /// an `https` URL, or an `http` URL on a loopback address.
    pub fn with_base_url(mut self, base_url: &str) -> Result<Self, InvalidEndpoint> {
        self.base_url = Some(checked_base_url(base_url)?);
        Ok(self)
    }

    /// Gives the raw body of each reply of the streaming service to
    /// `capture`, with its name, whatever its status: `console-list`,
    /// `session-start`, `session-state` (each poll), `msal-delivery`, and
    /// the console's replies in the SDP exchange (`sdp-answer`) and in the
    /// ICE exchange (`ice-candidates`). The keepalive and stop replies are
    /// not given.
    ///
    /// This is for recording fixtures. A body holds console names and IDs,
    /// a session path, network addresses, and the ICE password and
    /// certificate fingerprint of one connection, so `capture` must keep it
    /// private. The client itself never logs a body.
    pub fn with_reply_capture(
        mut self,
        capture: impl Fn(&'static str, &[u8]) + Send + Sync + 'static,
    ) -> Self {
        self.capture = Some(Box::new(capture));
        self
    }

    /// Hands `body` to the capture, when there is one.
    pub(crate) fn capture(&self, exchange: &'static str, body: &[u8]) {
        if let Some(capture) = &self.capture {
            capture(exchange, body);
        }
    }

    /// The source of the tokens.
    pub(crate) fn tokens(&self) -> &TokenManager {
        &self.tokens
    }

    /// Sends `request` with a valid streaming token and gives the response
    /// to `read`.
    ///
    /// After an HTTP 401 the tokens are refreshed and the request is sent
    /// one more time. After a second one the sign-in is forgotten, or for
    /// Xbox Cloud Gaming its token only.
    pub(crate) async fn exchange<T>(
        &self,
        request: Request<'_>,
        read: impl Fn(&Reply) -> Result<T, SignallingError>,
    ) -> Result<T, SignallingError> {
        let (request, read) = (&request, &read);
        self.tokens
            .call_with_streaming_token(self.offering, move |token| async move {
                match self.send(&token, request).await {
                    Ok(reply) if reply.status == StatusCode::UNAUTHORIZED => {
                        CallOutcome::Unauthorized
                    }
                    Ok(reply) => CallOutcome::Done(read(&reply)),
                    Err(error) => CallOutcome::Done(Err(error)),
                }
            })
            .await?
    }

    async fn send(
        &self,
        token: &StreamingToken,
        request: &Request<'_>,
    ) -> Result<Reply, SignallingError> {
        let (builder, body) = match request {
            Request::Get { path } => (self.http.get(self.url(token, path)?), None),
            Request::List { path, query, .. } => {
                let mut url = self.url(token, path)?;
                url.set_query(*query);
                (self.http.get(url), None)
            }
            Request::Post { path, body } => (self.http.post(self.url(token, path)?), Some(body)),
            Request::PostEmpty { path } => (self.http.post(self.url(token, path)?), None),
            Request::Delete { path } => (self.http.delete(self.url(token, path)?), None),
        };
        // The content type is set before the body is added, so that the
        // body does not add a second one.
        let builder = builder
            .header(ACCEPT, JSON)
            .header(CONTENT_TYPE, JSON)
            .header(CLIENT_HEADER, CLIENT_VALUE)
            .header(DEVICE_INFO_HEADER, self.asked_resolution().device_info())
            .bearer_auth(token.token.expose());
        let builder = match body {
            Some(body) => builder.json(body),
            None => builder,
        };
        let service = self.service();
        Ok(match request {
            Request::List { limit, .. } => self.http.send_up_to(service, builder, *limit).await?,
            _ => self.http.send(service, builder).await?,
        })
    }

    /// The service that an error names.
    fn service(&self) -> Service {
        match self.offering {
            Offering::Home => Service::XhomeStreaming,
            Offering::Cloud => Service::XcloudStreaming,
        }
    }

    fn url(&self, token: &StreamingToken, path: &str) -> Result<Url, SignallingError> {
        request_url(self.base_url.as_ref(), token, &mut self.wanted(), path)
    }
}

/// The address of a request: `path` on the replacement base URL, or on the
/// base address of the region `wanted`, else of the default one.
fn request_url(
    replacement: Option<&Url>,
    token: &StreamingToken,
    wanted: &mut Wanted,
    path: &str,
) -> Result<Url, SignallingError> {
    let base = match replacement {
        Some(base) => base,
        None => {
            let chosen = wanted.name.as_deref().and_then(|name| {
                let mut regions = token.regions.iter();
                regions.find(|region| region.name.eq_ignore_ascii_case(name))
            });
            if chosen.is_none() && wanted.name.is_some() && !wanted.warned {
                wanted.warned = true;
                // Without the name, which tells where the user is.
                tracing::warn!("the service does not offer the chosen region; using its default");
            }
            &chosen
                .or_else(|| token.default_region())
                .ok_or(SignallingError::NoDefaultRegion)?
                .base_uri
        }
    };
    let mut url = base.clone();
    url.set_path(path);
    Ok(url)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use seriousx_auth::{Region, Secret};

    use super::*;

    fn token(regions: &[(&str, &str, bool)]) -> StreamingToken {
        StreamingToken {
            token: Secret::new("fake-streaming-token".to_owned()).unwrap(),
            expires_in: Duration::from_secs(60),
            regions: regions
                .iter()
                .map(|&(name, base_uri, is_default)| Region {
                    name: name.to_owned(),
                    base_uri: Url::parse(base_uri).unwrap(),
                    is_default,
                })
                .collect(),
        }
    }

    #[test]
    fn a_request_goes_to_the_default_region() {
        let token = token(&[
            ("RegionOne", "https://one.example.test", false),
            ("RegionTwo", "https://two.example.test", true),
        ]);

        let url = request_url(None, &token, &mut Wanted::default(), "/v6/servers/home").unwrap();

        assert_eq!(url.as_str(), "https://two.example.test/v6/servers/home");
    }

    #[test]
    fn a_token_without_a_default_region_gives_no_address() {
        let token = token(&[("RegionOne", "https://one.example.test", false)]);

        let result = request_url(None, &token, &mut Wanted::default(), "/v6/servers/home");

        assert!(matches!(result, Err(SignallingError::NoDefaultRegion)));
    }

    #[test]
    fn a_request_goes_to_the_chosen_region_or_else_to_the_default() {
        let token = token(&[
            ("RegionOne", "https://one.example.test", false),
            ("RegionTwo", "https://two.example.test", true),
        ]);
        let path = "/v5/sessions/cloud/play";
        for (name, host, warned) in [
            (None, "two", false),
            (Some("RegionOne"), "one", false),
            (Some("regionone"), "one", false),
            (Some("RegionTwo"), "two", false),
            (Some("RegionThree"), "two", true),
        ] {
            let mut wanted = Wanted {
                name: name.map(str::to_owned),
                warned: false,
            };
            for _ in 0..2 {
                let url = request_url(None, &token, &mut wanted, path).unwrap();
                assert_eq!(url.as_str(), format!("https://{host}.example.test{path}"));
                assert_eq!(wanted.warned, warned, "{name:?}");
            }
        }
    }

    #[test]
    fn a_replacement_base_url_is_used_in_place_of_the_region() {
        let token = token(&[("RegionOne", "https://one.example.test", true)]);
        let replacement = Url::parse("http://127.0.0.1:9000").unwrap();

        let url = request_url(
            Some(&replacement),
            &token,
            &mut Wanted::default(),
            "/v6/servers/home",
        )
        .unwrap();

        assert_eq!(url.as_str(), "http://127.0.0.1:9000/v6/servers/home");
    }
}
