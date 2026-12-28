//! One request to an Xbox Live service for the user's own data: a game's
//! progress (#249), the friends (#250) and the games owned (#252).
//! The URLs and the answers name the user and what the user plays, so nothing
//! of them is logged beyond the service and the status.

use std::time::Duration;

use reqwest::{
    RequestBuilder, StatusCode,
    header::{ACCEPT_LANGUAGE, AUTHORIZATION},
};
use serde::{Serialize, de::DeserializeOwned};
use seriousx_auth::{AuthError, Endpoints, Http, Service, XboxToken};

const CONTRACT_HEADER: &str = "x-xbl-contract-version";
/// The longest wait that a busy service is given. After a longer one the
/// user has turned to something else.
const LONGEST_WAIT: Duration = Duration::from_secs(20);

/// Why a service gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ApiError {
    /// The sign-in gave no token for it.
    NoToken,
    /// It refused, or its answer could not be read.
    Refused,
    /// It could not be reached.
    Unreachable,
}

/// The client of the services.
#[derive(Clone)]
pub(crate) struct XboxApi {
    http: std::sync::Arc<Http>,
    endpoints: Endpoints,
}

/// The largest answer read from most services, in bytes.
pub(crate) const USUAL_LIMIT: usize = 1024 * 1024;

/// Where a request goes: the service, the version of its contract, the path
/// and the query; and the largest answer read, in bytes.
pub(crate) struct Target<'a> {
    pub(crate) service: Service,
    pub(crate) contract: &'static str,
    pub(crate) path: &'a str,
    pub(crate) query: &'a [(&'a str, &'a str)],
    pub(crate) limit: usize,
}

impl XboxApi {
    /// A client for the production services.
    pub(crate) fn new() -> Result<Self, AuthError> {
        Ok(Self {
            http: std::sync::Arc::new(Http::new()?),
            endpoints: Endpoints::production(),
        })
    }

    /// Sends the requests to `services` to `base_url`, for a test's local
    /// server.
    #[cfg(test)]
    pub(crate) fn with_base_url(mut self, services: &[Service], base_url: &str) -> Self {
        for service in services {
            self.endpoints = self.endpoints.with_base_url(*service, base_url).unwrap();
        }
        self
    }

    /// Asks `target` with `token`, for texts in `language`.
    pub(crate) async fn get<T: DeserializeOwned>(
        &self,
        token: &XboxToken,
        language: &str,
        target: &Target<'_>,
    ) -> Result<T, ApiError> {
        let request = self.http.get(self.url(target));
        self.send(token, language, target, request).await
    }

    /// [`XboxApi::get`] with `body` as JSON, by POST.
    pub(crate) async fn post<T: DeserializeOwned>(
        &self,
        token: &XboxToken,
        language: &str,
        target: &Target<'_>,
        body: &impl Serialize,
    ) -> Result<T, ApiError> {
        let request = self.http.post(self.url(target)).json(body);
        self.send(token, language, target, request).await
    }

    fn url(&self, target: &Target<'_>) -> reqwest::Url {
        let mut url = self.endpoints.url(target.service, target.path);
        if !target.query.is_empty() {
            url.query_pairs_mut().extend_pairs(target.query);
        }
        url
    }

    /// Sends `request`, and once more when the service is busy and says for
    /// how long.
    async fn send<T: DeserializeOwned>(
        &self,
        token: &XboxToken,
        language: &str,
        target: &Target<'_>,
        request: RequestBuilder,
    ) -> Result<T, ApiError> {
        let request = request
            .header(CONTRACT_HEADER, target.contract)
            .header(ACCEPT_LANGUAGE, language)
            .header(
                AUTHORIZATION,
                format!("XBL3.0 x={};{}", token.user_hash, token.token.expose()),
            );
        let again = request.try_clone();
        let failed = |error: AuthError| {
            tracing::info!(%error, "an Xbox Live service could not be asked");
            match error {
                AuthError::Transport { .. } => ApiError::Unreachable,
                _ => ApiError::Refused,
            }
        };
        let service = target.service;
        let mut reply = self
            .http
            .send_up_to(service, request, target.limit)
            .await
            .map_err(failed)?;
        if reply.status == StatusCode::TOO_MANY_REQUESTS
            && let (Some(wait), Some(again)) = (reply.retry_after, again)
            && wait <= LONGEST_WAIT
        {
            tracing::info!(%service, seconds = wait.as_secs(), "waiting for a busy service");
            tokio::time::sleep(wait).await;
            reply = self
                .http
                .send_up_to(service, again, target.limit)
                .await
                .map_err(failed)?;
        }
        reply.success_json().map_err(failed)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::SystemTime;

    use serde_json::{Value, json};
    use seriousx_auth::Secret;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path, query_param},
    };

    use super::*;

    pub(crate) const XUID: &str = "2533274800000000";

    /// A token of a user that does not exist.
    pub(crate) fn token() -> XboxToken {
        XboxToken {
            token: Secret::new("web-token".to_owned()).unwrap(),
            user_hash: "1234567890".to_owned(),
            xuid: Some(XUID.to_owned()),
            gamertag: None,
            not_after: SystemTime::now() + Duration::from_secs(3600),
        }
    }

    const TARGET: Target<'_> = Target {
        service: Service::XboxAchievements,
        contract: "2",
        path: "/thing",
        query: &[("titleId", "7")],
        limit: USUAL_LIMIT,
    };

    async fn ask(server: &MockServer) -> Result<Value, ApiError> {
        XboxApi::new()
            .unwrap()
            .with_base_url(&[Service::XboxAchievements], &server.uri())
            .get(&token(), "fr", &TARGET)
            .await
    }

    #[tokio::test]
    async fn a_request_has_the_token_the_contract_and_the_language() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/thing"))
            .and(query_param("titleId", "7"))
            .and(header("authorization", "XBL3.0 x=1234567890;web-token"))
            .and(header(CONTRACT_HEADER, "2"))
            .and(header("accept-language", "fr"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "a": 1 })))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(ask(&server).await, Ok(json!({ "a": 1 })));
    }

    #[tokio::test]
    async fn a_busy_service_is_asked_once_more_after_the_wait_that_it_names() {
        let busy = |wait: &str| ResponseTemplate::new(429).insert_header("retry-after", wait);
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(busy("0"))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!(5)))
            .mount(&server)
            .await;
        assert_eq!(ask(&server).await, Ok(json!(5)));

        for (wait, requests) in [("0", 2), ("3600", 1)] {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .respond_with(busy(wait))
                .expect(requests)
                .mount(&server)
                .await;
            assert_eq!(ask(&server).await, Err(ApiError::Refused), "{wait}");
        }
    }

    #[tokio::test]
    async fn a_refusal_and_an_answer_that_cannot_be_read_are_told_from_no_answer() {
        for reply in [
            ResponseTemplate::new(403),
            ResponseTemplate::new(200).set_body_string("{ not json"),
        ] {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .respond_with(reply)
                .mount(&server)
                .await;
            assert_eq!(ask(&server).await, Err(ApiError::Refused));
        }
        // Nothing listens there once the listener is gone.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        let nowhere: Result<Value, ApiError> = XboxApi::new()
            .unwrap()
            .with_base_url(&[Service::XboxAchievements], &format!("http://{address}"))
            .get(&token(), "en", &TARGET)
            .await;
        assert_eq!(nowhere, Err(ApiError::Unreachable));
    }
}
