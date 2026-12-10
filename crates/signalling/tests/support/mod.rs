//! Shared parts of the signalling tests: a client whose sign-in is stored,
//! with a local server that plays every service. Every value is made up.

#![allow(dead_code, reason = "each test file uses a part of this module")]

use std::sync::Arc;

use seriousx_signalling::SignallingClient;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

#[path = "../../../auth/tests/support/mod.rs"]
pub mod auth;

use auth::{
    ACCESS_TOKEN, GSSV_PARTY, GSSV_TOKEN, MemoryStore, REFRESH_ONE, STREAMING_PATH, TOKEN_PATH,
    TestClock, USER_NOT_AFTER, USER_PATH, USER_TOKEN, XSTS_NOT_AFTER, XSTS_PATH, manager,
    microsoft_tokens_body, mount, ok, streaming_token_body, xbox_token_body,
};

pub const BEARER: &str = "Bearer fake-streaming-token";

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
/// method `http_method`. Mount it before the answer that follows.
pub async fn mount_unauthorized(server: &MockServer, http_method: &str, times: u64) {
    Mock::given(method(http_method))
        .respond_with(ResponseTemplate::new(401))
        .up_to_n_times(times)
        .expect(times)
        .mount(server)
        .await;
}
