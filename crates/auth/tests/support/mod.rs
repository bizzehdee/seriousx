//! Shared parts of the `TokenManager` tests: a local server that plays every
//! service, a store in memory and a clock the test moves. Every value is made up.

#![allow(dead_code, reason = "each test file uses a part of this module")]

use std::{
    future::{Ready, ready},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime},
};

use serde_json::{Value, json};
use seriousx_auth::{
    AuthClient, ClientId, CredentialStore, Endpoints, Secret, Service, StoreError, TokenManager,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_string_contains, method, path},
};

pub const CLIENT_ID: &str = "0000-test-client";
pub const DEVICE_CODE: &str = "fake-device-code";
pub const ACCESS_TOKEN: &str = "fake-access-token";
pub const REFRESH_ONE: &str = "fake-refresh-token-one";
pub const REFRESH_TWO: &str = "fake-refresh-token-two";
pub const USER_TOKEN: &str = "fake-user-token";
pub const WEB_TOKEN: &str = "fake-web-token";
pub const GSSV_TOKEN: &str = "fake-gssv-token";
pub const STREAMING_TOKEN: &str = "fake-streaming-token";
pub const MSAL_TOKEN: &str = "fake-msal-token";

pub const DEVICE_CODE_PATH: &str = "/consumers/oauth2/v2.0/devicecode";
pub const TOKEN_PATH: &str = "/consumers/oauth2/v2.0/token";
pub const USER_PATH: &str = "/user/authenticate";
pub const XSTS_PATH: &str = "/xsts/authorize";
pub const STREAMING_PATH: &str = "/v2/login/user";
pub const MSAL_PATH: &str = "/oauth20_token.srf";

pub const WEB_PARTY: &str = "http://xboxlive.com";
pub const GSSV_PARTY: &str = "http://gssv.xboxlive.com/";

/// 2026-12-10 12:34:56 UTC, the time every test starts at.
pub const START_UNIX_SECS: u64 = 1_796_906_096;
pub const CODE_LIFETIME: Duration = Duration::from_secs(900);
pub const ACCESS_LIFETIME: Duration = Duration::from_secs(3600);
pub const STREAMING_LIFETIME: Duration = Duration::from_secs(14_400);
/// The user token of the fixtures expires four days after the start.
pub const USER_NOT_AFTER: &str = "2026-12-14T12:34:56.0000000Z";
/// The XSTS tokens of the fixtures expire sixteen hours after the start.
pub const XSTS_NOT_AFTER: &str = "2026-12-11T04:34:56.0000000Z";
pub const FIVE_DAYS: Duration = Duration::from_secs(5 * 24 * 3600);

/// A store in memory that a test can read, and can make fail.
#[derive(Clone, Default)]
pub struct MemoryStore(Arc<MemoryStoreInner>);

#[derive(Default)]
struct MemoryStoreInner {
    value: Mutex<Option<String>>,
    fail_saves: AtomicBool,
    fail_loads: AtomicBool,
    fail_deletes: AtomicBool,
}

impl MemoryStore {
    pub fn holding(value: &str) -> Self {
        let store = Self::default();
        *store.0.value.lock().unwrap() = Some(value.to_owned());
        store
    }

    pub fn stored(&self) -> Option<String> {
        self.0.value.lock().unwrap().clone()
    }

    pub fn fail_saves(&self) {
        self.0.fail_saves.store(true, Ordering::SeqCst);
    }

    pub fn fail_loads(&self) {
        self.0.fail_loads.store(true, Ordering::SeqCst);
    }

    pub fn fail_deletes(&self) {
        self.0.fail_deletes.store(true, Ordering::SeqCst);
    }
}

impl CredentialStore for MemoryStore {
    fn save(&self, refresh_token: &Secret) -> Result<(), StoreError> {
        if self.0.fail_saves.load(Ordering::SeqCst) {
            return Err(StoreError::Unexpected {
                condition: "a test failure",
            });
        }
        *self.0.value.lock().unwrap() = Some(refresh_token.expose().to_owned());
        Ok(())
    }

    fn load(&self) -> Result<Option<Secret>, StoreError> {
        if self.0.fail_loads.load(Ordering::SeqCst) {
            return Err(StoreError::Unexpected {
                condition: "a test failure",
            });
        }
        Ok(self
            .stored()
            .map(|value| Secret::new(value).expect("the test stores no empty value")))
    }

    fn delete(&self) -> Result<(), StoreError> {
        if self.0.fail_deletes.load(Ordering::SeqCst) {
            return Err(StoreError::Unexpected {
                condition: "a test failure",
            });
        }
        *self.0.value.lock().unwrap() = None;
        Ok(())
    }
}

/// A clock that stands still until the test moves it.
#[derive(Clone)]
pub struct TestClock(Arc<Mutex<SystemTime>>);

impl TestClock {
    pub fn at_start() -> Self {
        Self(Arc::new(Mutex::new(
            SystemTime::UNIX_EPOCH + Duration::from_secs(START_UNIX_SECS),
        )))
    }

    pub fn now(&self) -> SystemTime {
        *self.0.lock().unwrap()
    }

    pub fn advance(&self, duration: Duration) {
        *self.0.lock().unwrap() += duration;
    }
}

pub fn manager(server: &MockServer, store: &MemoryStore, clock: &TestClock) -> TokenManager {
    manager_with(client(server), store, clock)
}

/// A client that sends every request to `server`.
pub fn client(server: &MockServer) -> AuthClient {
    let mut endpoints = Endpoints::production();
    for service in [
        Service::MicrosoftLogin,
        Service::MicrosoftLive,
        Service::XboxUserAuth,
        Service::XboxXsts,
        Service::XhomeStreaming,
        Service::XcloudStreaming,
        Service::XcloudFreeStreaming,
    ] {
        endpoints = endpoints.with_base_url(service, &server.uri()).unwrap();
    }
    AuthClient::new(ClientId::new(CLIENT_ID).unwrap(), endpoints).unwrap()
}

pub fn manager_with(client: AuthClient, store: &MemoryStore, clock: &TestClock) -> TokenManager {
    let clock = clock.clone();
    TokenManager::new(
        client,
        Box::new(store.clone()),
        Arc::new(move || clock.now()),
    )
}

/// A sleep function that returns at once.
pub fn no_wait(_: Duration) -> Ready<()> {
    ready(())
}

/// Mounts an answer for requests to `request_path` whose body holds
/// `body_part`, and requires exactly `times` such requests.
pub async fn mount(
    server: &MockServer,
    request_path: &str,
    body_part: &str,
    response: ResponseTemplate,
    times: u64,
) {
    Mock::given(method("POST"))
        .and(path(request_path))
        .and(body_string_contains(body_part))
        .respond_with(response)
        .expect(times)
        .mount(server)
        .await;
}

pub fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

pub fn oauth_error(code: &str) -> ResponseTemplate {
    ResponseTemplate::new(400).set_body_json(json!({ "error": code }))
}

pub fn device_code_body() -> Value {
    json!({
        "device_code": DEVICE_CODE,
        "user_code": "ABCD1234",
        "verification_uri": "https://login.example.test/device",
        "expires_in": CODE_LIFETIME.as_secs(),
        "interval": 5
    })
}

pub fn microsoft_tokens_body(refresh_token: &str) -> Value {
    json!({
        "token_type": "Bearer",
        "expires_in": ACCESS_LIFETIME.as_secs(),
        "access_token": ACCESS_TOKEN,
        "refresh_token": refresh_token
    })
}

pub fn xbox_token_body(token: &str, not_after: &str) -> Value {
    json!({
        "IssueInstant": "2026-12-10T12:34:56.0000000Z",
        "NotAfter": not_after,
        "Token": token,
        "DisplayClaims": { "xui": [{ "uhs": "0000000000000000001" }] }
    })
}

pub fn streaming_token_body() -> Value {
    json!({
        "gsToken": STREAMING_TOKEN,
        "durationInSeconds": STREAMING_LIFETIME.as_secs(),
        "offeringSettings": { "regions": [
            { "name": "RegionOne", "baseUri": "https://one.example.test", "isDefault": true }
        ] }
    })
}

/// Mounts the device code request and a poll that succeeds at once.
pub async fn mount_sign_in(server: &MockServer) {
    mount(
        server,
        DEVICE_CODE_PATH,
        "client_id",
        ok(device_code_body()),
        1,
    )
    .await;
    mount(
        server,
        TOKEN_PATH,
        "device_code=",
        ok(microsoft_tokens_body(REFRESH_ONE)),
        1,
    )
    .await;
}

/// The number of requests a test expects for each link of the chain to the
/// streaming token.
pub struct ChainCounts {
    pub user: u64,
    pub web: u64,
    pub gssv: u64,
    pub streaming: u64,
}

pub async fn mount_chain(server: &MockServer, counts: ChainCounts) {
    mount(
        server,
        USER_PATH,
        ACCESS_TOKEN,
        ok(xbox_token_body(USER_TOKEN, USER_NOT_AFTER)),
        counts.user,
    )
    .await;
    mount(
        server,
        XSTS_PATH,
        WEB_PARTY,
        ok(xbox_token_body(WEB_TOKEN, XSTS_NOT_AFTER)),
        counts.web,
    )
    .await;
    mount(
        server,
        XSTS_PATH,
        GSSV_PARTY,
        ok(xbox_token_body(GSSV_TOKEN, XSTS_NOT_AFTER)),
        counts.gssv,
    )
    .await;
    mount(
        server,
        STREAMING_PATH,
        GSSV_TOKEN,
        ok(streaming_token_body()),
        counts.streaming,
    )
    .await;
}

pub async fn sign_in(manager: &TokenManager) {
    let code = manager.start_sign_in().await.unwrap();
    manager.complete_sign_in(&code, no_wait).await.unwrap();
}

/// The shortest run of token characters that the fixture check looks at.
const MIN_SECRET_RUN: usize = 40;

/// The values in `text` shaped like a live token: a JWT, or a run of at
/// least [`MIN_SECRET_RUN`] base64 characters that mixes lower case, upper
/// case and digits and is not made of placeholders (`x`, `X`, `0`).
pub fn token_shaped(text: &str) -> Vec<String> {
    let is_token_char =
        |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=' | '_' | '-');
    text.split(|c: char| !is_token_char(c))
        .filter(|run| {
            let jwt = run.starts_with("eyJ") && run.len() > 10;
            let long_mixed = run.len() >= MIN_SECRET_RUN
                && run.chars().any(|c| c.is_ascii_lowercase())
                && run.chars().any(|c| c.is_ascii_uppercase())
                && run.chars().any(|c| c.is_ascii_digit())
                && run
                    .chars()
                    .any(|c| c.is_ascii_alphanumeric() && !matches!(c, 'x' | 'X' | '0'));
            jwt || long_mixed
        })
        .map(str::to_owned)
        .collect()
}

/// Fails when a file in the folder `fixtures` holds a value shaped like a
/// live token. The message names the file, not the value.
pub fn assert_no_token_in_fixtures(fixtures: &std::path::Path) {
    let mut checked = 0;
    for entry in std::fs::read_dir(fixtures).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let found = token_shaped(&text).len();
        assert_eq!(
            found,
            0,
            "{} holds {found} token-shaped values",
            path.display()
        );
        checked += 1;
    }
    assert!(checked > 0, "no fixture in {}", fixtures.display());
}
