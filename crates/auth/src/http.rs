//! One HTTP exchange with a service, with the limits every request shares.

use std::{io, time::Duration};

use reqwest::{RequestBuilder, StatusCode, Url, header::RETRY_AFTER, redirect};
use serde::de::DeserializeOwned;

use crate::error::{AuthError, Service};

/// The largest response body the client reads. The largest expected body is
/// a token response of a few kilobytes.
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// The longest a file may take (#266). One that stops arriving fails after
/// [`REQUEST_TIMEOUT`].
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60 * 60);

/// The HTTP client that every request to a service goes through.
///
/// It sets the time limits, follows no redirect and reads no body over the
/// size limit.
pub struct Http(reqwest::Client);

/// Why a file could not be downloaded.
#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error(transparent)]
    Http(#[from] AuthError),
    #[error("the file has another size than the service said")]
    Size,
    #[error("the file could not be written: {0}")]
    Write(#[source] io::Error),
}

/// The status and the size-limited body of a response.
pub struct Reply {
    service: Service,
    /// The HTTP status of the response.
    pub status: StatusCode,
    /// How long a busy service asks to be left alone, when it says so in
    /// seconds (#249).
    pub retry_after: Option<Duration>,
    body: Vec<u8>,
}

impl Http {
    /// Creates the client.
    pub fn new() -> Result<Self, AuthError> {
        reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .read_timeout(REQUEST_TIMEOUT)
            // A request that carries a token must not be sent on to
            // whatever host a redirect names.
            .redirect(redirect::Policy::none())
            .build()
            .map(Self)
            .map_err(AuthError::ClientSetup)
    }

    /// Starts a GET request.
    pub fn get(&self, url: Url) -> RequestBuilder {
        self.0.get(url)
    }

    /// Starts a POST request.
    pub fn post(&self, url: Url) -> RequestBuilder {
        self.0.post(url)
    }

    /// Starts a DELETE request.
    pub fn delete(&self, url: Url) -> RequestBuilder {
        self.0.delete(url)
    }

    /// Sends the request and reads the response body, up to the size limit.
    ///
    /// `service` names the service in an error. No error holds the URL or
    /// the body.
    pub async fn send(
        &self,
        service: Service,
        request: RequestBuilder,
    ) -> Result<Reply, AuthError> {
        self.send_up_to(service, request, MAX_RESPONSE_BYTES).await
    }

    /// Sends the request for a file of `size` bytes, and gives its parts to
    /// `take` as they arrive (#266). No error holds the URL.
    pub async fn download(
        &self,
        service: Service,
        request: RequestBuilder,
        size: u64,
        mut take: impl FnMut(&[u8]) -> io::Result<()>,
    ) -> Result<(), DownloadError> {
        let transport = |source: reqwest::Error| AuthError::Transport {
            service,
            source: source.without_url(),
        };
        let request = request.timeout(DOWNLOAD_TIMEOUT);
        let mut response = request.send().await.map_err(transport)?;
        if !response.status().is_success() {
            let status = response.status().as_u16();
            return Err(AuthError::UnexpectedStatus { service, status }.into());
        }
        let mut left = size;
        while let Some(chunk) = response.chunk().await.map_err(transport)? {
            left = left
                .checked_sub(chunk.len() as u64)
                .ok_or(DownloadError::Size)?;
            take(&chunk).map_err(DownloadError::Write)?;
        }
        if left == 0 {
            Ok(())
        } else {
            Err(DownloadError::Size)
        }
    }

    /// [`Http::send`] for an answer known to be larger than others: its body
    /// may be `limit` bytes (#236).
    pub async fn send_up_to(
        &self,
        service: Service,
        request: RequestBuilder,
        limit: usize,
    ) -> Result<Reply, AuthError> {
        let transport = |source: reqwest::Error| AuthError::Transport {
            service,
            source: source.without_url(),
        };

        let mut response = request.send().await.map_err(transport)?;
        let status = response.status();
        let retry_after = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|value| value.to_str().ok()?.trim().parse().ok())
            .map(Duration::from_secs);
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(transport)? {
            if body.len() + chunk.len() > limit {
                return Err(AuthError::ResponseTooLarge { service, limit });
            }
            body.extend_from_slice(&chunk);
        }

        Ok(Reply {
            service,
            status,
            retry_after,
            body,
        })
    }
}

impl Reply {
    /// The body as it was received. A caller must not log it: the body of a
    /// token service holds tokens, and that of the streaming service holds
    /// network addresses.
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// Decodes the body. The error names where decoding failed and never
    /// quotes the body: `serde_json` messages can repeat string values.
    pub fn json<T: DeserializeOwned>(&self) -> Result<T, AuthError> {
        serde_json::from_slice(&self.body).map_err(|error| AuthError::InvalidResponse {
            service: self.service,
            category: error.classify(),
            line: error.line(),
            column: error.column(),
        })
    }

    /// Decodes the body of a successful response, and reports any other
    /// status as an error.
    pub fn success_json<T: DeserializeOwned>(&self) -> Result<T, AuthError> {
        self.require_success()?;
        self.json()
    }

    /// Reports a status that is not a success as an error, for a response
    /// whose body is not read.
    pub fn require_success(&self) -> Result<(), AuthError> {
        if self.status.is_success() {
            Ok(())
        } else {
            Err(AuthError::UnexpectedStatus {
                service: self.service,
                status: self.status.as_u16(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

    use super::*;

    async fn post_to(server: &MockServer) -> Result<Reply, AuthError> {
        let http = Http::new().unwrap();
        let url = Url::parse(&server.uri()).unwrap();
        http.send(Service::MicrosoftLogin, http.post(url)).await
    }

    #[tokio::test]
    async fn a_body_over_the_limit_is_rejected() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200).set_body_bytes(vec![b'a'; MAX_RESPONSE_BYTES + 1]),
            )
            .mount(&server)
            .await;

        let result = post_to(&server).await;

        assert!(matches!(result, Err(AuthError::ResponseTooLarge { .. })));
    }

    #[tokio::test]
    async fn a_file_is_whole_or_an_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7; 5000]))
            .mount(&server)
            .await;
        let http = Http::new().unwrap();
        let get = || http.get(Url::parse(&server.uri()).unwrap());
        for (size, whole) in [(5000, true), (4999, false), (5001, false)] {
            let mut file = Vec::new();
            let take = |part: &[u8]| {
                file.extend_from_slice(part);
                Ok(())
            };
            let result = http
                .download(Service::XboxMediaHub, get(), size, take)
                .await;
            if whole {
                assert!(result.is_ok() && file == vec![7; 5000]);
            } else {
                assert!(matches!(result, Err(DownloadError::Size)), "{size}");
            }
        }
        let full = |_: &[u8]| Err(io::ErrorKind::StorageFull.into());
        let result = http
            .download(Service::XboxMediaHub, get(), 5000, full)
            .await;
        assert!(matches!(result, Err(DownloadError::Write(_))));
    }

    #[tokio::test]
    async fn a_redirect_is_not_followed() {
        let target = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200))
            .expect(0)
            .mount(&target)
            .await;
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(307).insert_header("Location", target.uri()))
            .mount(&server)
            .await;

        let reply = post_to(&server).await.unwrap();

        assert_eq!(reply.status.as_u16(), 307);
    }
}
