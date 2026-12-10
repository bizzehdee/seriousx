//! Shared parts of the signalling tests: a client whose sign-in is stored,
//! with a local server that plays every service. Every value is made up.

#![allow(dead_code, reason = "each test file uses a part of this module")]

use std::{
    future::{Ready, ready},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use seriousx_signalling::{Console, Session, SignallingClient};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

#[path = "../../../auth/tests/support/mod.rs"]
pub mod auth;

use auth::{
    ACCESS_TOKEN, GSSV_PARTY, GSSV_TOKEN, MemoryStore, REFRESH_ONE, STREAMING_PATH, TOKEN_PATH,
    TestClock, USER_NOT_AFTER, USER_PATH, USER_TOKEN, XSTS_NOT_AFTER, XSTS_PATH, manager,
    microsoft_tokens_body, mount, ok, streaming_token_body, xbox_token_body,
};

pub const BEARER: &str = "Bearer fake-streaming-token";
pub const CONSOLES_PATH: &str = "/v6/servers/home";
pub const SERVER_ID: &str = "F000000000000001";
pub const SESSION_PATH: &str = "/v5/sessions/home/00000000-0000-0000-0000-000000000000";
pub const PLAY_PATH: &str = "/v5/sessions/home/play";
pub const STATE_PATH: &str = "/v5/sessions/home/00000000-0000-0000-0000-000000000000/state";
pub const CONNECT_PATH: &str = "/v5/sessions/home/00000000-0000-0000-0000-000000000000/connect";
pub const SDP_PATH: &str = "/v5/sessions/home/00000000-0000-0000-0000-000000000000/sdp";
pub const ICE_PATH: &str = "/v5/sessions/home/00000000-0000-0000-0000-000000000000/ice";
pub const KEEPALIVE_PATH: &str = "/v5/sessions/home/00000000-0000-0000-0000-000000000000/keepalive";

/// Returns a client whose requests go to `server`, and the store that
/// holds its sign-in.
///
/// `token_runs` is the number of times the test expects the chain from the
/// refresh token to the streaming token to run: one, and one more after
/// each HTTP 401.
pub async fn signed_in_client(
    server: &MockServer,
    token_runs: u64,
) -> (SignallingClient, MemoryStore) {
    for (path, body_part, body) in [
        (
            TOKEN_PATH,
            "grant_type=refresh_token",
            microsoft_tokens_body(REFRESH_ONE),
        ),
        (
            USER_PATH,
            ACCESS_TOKEN,
            xbox_token_body(USER_TOKEN, USER_NOT_AFTER),
        ),
        (
            XSTS_PATH,
            GSSV_PARTY,
            xbox_token_body(GSSV_TOKEN, XSTS_NOT_AFTER),
        ),
        (STREAMING_PATH, GSSV_TOKEN, streaming_token_body()),
    ] {
        mount(server, path, body_part, ok(body), token_runs).await;
    }

    let store = MemoryStore::holding(REFRESH_ONE);
    let manager = manager(server, &store, &TestClock::at_start());
    assert!(manager.restore().await.unwrap());
    let client = SignallingClient::new(Arc::new(manager))
        .unwrap()
        .with_base_url(&server.uri())
        .unwrap();
    (client, store)
}

/// Mounts an answer of HTTP 401 for the first `times` requests with the
/// method `http_method` to `request_path`. Mount it before the answer that
/// follows.
pub async fn mount_unauthorized(
    server: &MockServer,
    http_method: &str,
    request_path: &str,
    times: u64,
) {
    Mock::given(method(http_method))
        .and(path(request_path))
        .respond_with(ResponseTemplate::new(401))
        .up_to_n_times(times)
        .expect(times)
        .mount(server)
        .await;
}

pub fn console_body(name: &str, server_id: &str) -> Value {
    json!({
        "deviceName": name,
        "serverId": server_id,
        "powerState": "ConnectedStandby",
        "consoleType": "XboxSeriesX",
        "playPath": "v5/sessions/home/play",
        "outOfHomeWarning": false,
        "wirelessWarning": false,
        "isDevKit": false
    })
}

pub fn console_list_body(consoles: &[Value], continuation_token: Value) -> Value {
    json!({
        "totalItems": consoles.len(),
        "results": consoles,
        "continuationToken": continuation_token
    })
}

/// Returns a console with the server ID [`SERVER_ID`], read from a console
/// list that the server answers one time.
pub async fn console(server: &MockServer, client: &SignallingClient) -> Console {
    let consoles = [console_body("Living room", SERVER_ID)];
    Mock::given(method("GET"))
        .and(path(CONSOLES_PATH))
        .respond_with(ok(console_list_body(&consoles, Value::Null)))
        .expect(1)
        .mount(server)
        .await;
    client.consoles().await.unwrap().consoles.remove(0)
}

/// Returns a session with the path [`SESSION_PATH`], started with a console
/// list and a session start that the server answers one time each.
pub async fn session(server: &MockServer, client: &SignallingClient) -> Session {
    let console = console(server, client).await;
    Mock::given(method("POST"))
        .and(path(PLAY_PATH))
        .respond_with(ok(json!({
            "sessionId": "00000000-0000-0000-0000-000000000000",
            "sessionPath": &SESSION_PATH[1..],
            "state": "Provisioning"
        })))
        .expect(1)
        .mount(server)
        .await;
    client.start_session(&console).await.unwrap()
}

/// Mounts one answer to the state request for each entry of `responses`,
/// given in that order, one time each.
pub async fn mount_states(server: &MockServer, responses: &[Value]) {
    for response in responses {
        Mock::given(method("GET"))
            .and(path(STATE_PATH))
            .respond_with(ok(response.clone()))
            .up_to_n_times(1)
            .expect(1)
            .mount(server)
            .await;
    }
}

pub fn state(name: &str) -> Value {
    json!({ "state": name })
}

/// A clock that only a sleep moves, so that a wait takes no real time.
#[derive(Clone)]
pub struct TestTime {
    start: Instant,
    slept: Arc<Mutex<Duration>>,
}

impl TestTime {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            slept: Arc::default(),
        }
    }

    pub fn now(&self) -> Instant {
        self.start + self.slept()
    }

    pub fn sleep(&self, duration: Duration) -> Ready<()> {
        *self.slept.lock().unwrap() += duration;
        ready(())
    }

    /// The total of every sleep.
    pub fn slept(&self) -> Duration {
        *self.slept.lock().unwrap()
    }
}
