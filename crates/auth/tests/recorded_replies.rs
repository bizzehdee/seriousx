//! The replies of the real sign-in services, read by the client.
//!
//! The fixtures are the replies of a sign-in on 2026-12-12, saved by
//! `seriousx sign-in --capture` and `record --capture`. The capture replaced
//! every token and identifier with a placeholder of the same shape. By hand,
//! the times were moved to the start of the tests' clock, keeping each
//! token's lifetime and the number of digits of its fractions of a second,
//! and the default streaming region was moved to another region. The keys
//! are in alphabetical order, not in the services' order: see
//! `.learnings/serde-json-value-sorts-keys.md`.

mod support;

use std::{
    path::Path,
    time::{Duration, SystemTime},
};

use serde_json::Value;
use seriousx_auth::{AuthState, Offering};
use support::*;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_string_contains, method, path},
};

const DEVICE_CODE_REPLY: &str = include_str!("fixtures/device-code.json");
const PENDING_REPLY: &str = include_str!("fixtures/device-code-pending.json");
const TOKEN_REPLY: &str = include_str!("fixtures/device-code-token.json");
const REFRESH_REPLY: &str = include_str!("fixtures/microsoft-refresh.json");
const USER_TOKEN_REPLY: &str = include_str!("fixtures/xbox-user-token.json");
const WEB_TOKEN_REPLY: &str = include_str!("fixtures/xsts-token-web.json");
const GSSV_TOKEN_REPLY: &str = include_str!("fixtures/xsts-token-gssv.json");
const STREAMING_REPLY: &str = include_str!("fixtures/streaming-token.json");

/// 2026-12-11 04:34:57 UTC, the web token's `NotAfter`, without its
/// fraction of a second.
const WEB_NOT_AFTER_UNIX_SECS: u64 = 1_796_963_697;

fn reply(status: u16, body: &str) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_raw(body, "application/json")
}

/// The string value of `field` in the fixture `body`.
fn field(body: &str, field: &str) -> String {
    serde_json::from_str::<Value>(body).unwrap()[field]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn mount_reply(server: &MockServer, at: &str, body_part: &str, reply: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(at))
        .and(body_string_contains(body_part))
        .respond_with(reply)
        .expect(1)
        .mount(server)
        .await;
}

/// Mounts the chain from the Microsoft access token to the streaming token.
async fn mount_recorded_chain(server: &MockServer) {
    mount_reply(server, USER_PATH, "RpsTicket", reply(200, USER_TOKEN_REPLY)).await;
    mount_reply(server, XSTS_PATH, WEB_PARTY, reply(200, WEB_TOKEN_REPLY)).await;
    mount_reply(server, XSTS_PATH, GSSV_PARTY, reply(200, GSSV_TOKEN_REPLY)).await;
    mount_reply(
        server,
        STREAMING_PATH,
        "offeringId",
        reply(200, STREAMING_REPLY),
    )
    .await;
}

#[tokio::test]
async fn a_recorded_sign_in_with_a_code_is_read() {
    let server = MockServer::start().await;
    mount_reply(
        &server,
        DEVICE_CODE_PATH,
        "client_id",
        reply(200, DEVICE_CODE_REPLY),
    )
    .await;
    // One poll before the user signed in, then the tokens.
    Mock::given(method("POST"))
        .and(path(TOKEN_PATH))
        .and(body_string_contains("device_code="))
        .respond_with(reply(400, PENDING_REPLY))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    mount_reply(&server, TOKEN_PATH, "device_code=", reply(200, TOKEN_REPLY)).await;
    mount_recorded_chain(&server).await;
    let store = MemoryStore::default();
    let manager = manager(&server, &store, &TestClock::at_start());

    let code = manager.start_sign_in().await.unwrap();
    manager.complete_sign_in(&code, no_wait).await.unwrap();
    let web = manager.web_token().await.unwrap();
    let streaming = manager.streaming_token(Offering::Home).await.unwrap();

    assert_eq!(code.verification_uri(), "https://www.microsoft.com/link");
    assert_eq!(code.expires_in(), Duration::from_secs(900));
    assert_eq!(manager.state(), AuthState::SignedIn);
    assert_eq!(store.stored(), Some(field(TOKEN_REPLY, "refresh_token")));
    assert_eq!(
        web.not_after
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
        WEB_NOT_AFTER_UNIX_SECS
    );
    assert_eq!(web.xuid.as_deref(), Some("0000000000000000"));
    assert_eq!(web.gamertag.as_deref(), Some("Xxxxxxxxxxxx"));
    assert_eq!(streaming.expires_in, Duration::from_secs(14_400));
    assert_eq!(streaming.regions.len(), 3);
    assert_eq!(
        streaming
            .default_region()
            .map(|region| region.name.as_str()),
        Some("WestUS2")
    );
}

#[tokio::test]
async fn a_recorded_refresh_restores_the_sign_in() {
    let server = MockServer::start().await;
    mount_reply(
        &server,
        TOKEN_PATH,
        "grant_type=refresh_token",
        reply(200, REFRESH_REPLY),
    )
    .await;
    mount_recorded_chain(&server).await;
    let store = MemoryStore::holding(REFRESH_ONE);
    let manager = manager(&server, &store, &TestClock::at_start());

    assert!(manager.restore().await.unwrap());
    manager.web_token().await.unwrap();
    manager.streaming_token(Offering::Home).await.unwrap();

    assert_eq!(manager.state(), AuthState::SignedIn);
    assert_eq!(store.stored(), Some(field(REFRESH_REPLY, "refresh_token")));
}

#[test]
fn no_fixture_holds_a_live_token() {
    assert_no_token_in_fixtures(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"));
}

#[test]
fn the_fixture_check_finds_a_token_and_passes_a_placeholder() {
    // Made up: the shape of a JWT and of a long random value.
    let jwt = "eyJhbGciOiJub25lIn0.e30.";
    let long = "Ab3dEf6hIj9kLm2nOp5qRs8tUv1wXy4zAb7dEf0hIj";
    let placeholder = "xxXxx0xxXxXXX0XxX0XXXXXxXxXxXx0Xx-_XxXxxXX0";

    assert_eq!(token_shaped(jwt), ["eyJhbGciOiJub25lIn0"]);
    assert_eq!(token_shaped(long), [long]);
    assert!(token_shaped(placeholder).is_empty());
    assert!(token_shaped("v5/sessions/home/00000000-0000-0000-0000-000000000000").is_empty());
}
