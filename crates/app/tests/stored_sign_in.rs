//! The use of the stored sign-in against a local server. Every value is
//! made up.

mod support;

use seriousx_app::stored_sign_in::{StoredSignInError, use_stored_sign_in};
use seriousx_auth::AuthState;
use support::auth::{
    MemoryStore, REFRESH_ONE, TOKEN_PATH, TestClock, manager, microsoft_tokens_body, mount,
    oauth_error, ok,
};
use wiremock::{MockServer, ResponseTemplate};

const REFRESH_REQUEST: &str = "grant_type=refresh_token";

#[tokio::test]
async fn a_stored_sign_in_is_used() {
    let server = MockServer::start().await;
    let response = ok(microsoft_tokens_body(REFRESH_ONE));
    mount(&server, TOKEN_PATH, REFRESH_REQUEST, response, 1).await;
    let store = MemoryStore::holding(REFRESH_ONE);
    let manager = manager(&server, &store, &TestClock::at_start());

    use_stored_sign_in(&manager).await.unwrap();

    assert_eq!(manager.state(), AuthState::SignedIn);
}

#[tokio::test]
async fn without_a_stored_sign_in_the_error_names_the_sign_in_subcommand() {
    let server = MockServer::start().await;
    let manager = manager(&server, &MemoryStore::default(), &TestClock::at_start());

    let error = use_stored_sign_in(&manager).await.unwrap_err();

    assert!(matches!(error, StoredSignInError::Missing), "{error:?}");
    assert_eq!(
        error.to_string(),
        "no sign-in is stored; run `seriousx sign-in` first"
    );
}

#[tokio::test]
async fn a_rejected_stored_sign_in_is_reported_and_deleted() {
    let server = MockServer::start().await;
    let response = oauth_error("invalid_grant");
    mount(&server, TOKEN_PATH, REFRESH_REQUEST, response, 1).await;
    let store = MemoryStore::holding(REFRESH_ONE);
    let manager = manager(&server, &store, &TestClock::at_start());

    let error = use_stored_sign_in(&manager).await.unwrap_err();

    assert!(matches!(error, StoredSignInError::Rejected), "{error:?}");
    assert_eq!(store.stored(), None);
}

#[tokio::test]
async fn another_failure_keeps_the_stored_sign_in() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(503);
    mount(&server, TOKEN_PATH, REFRESH_REQUEST, response, 1).await;
    let store = MemoryStore::holding(REFRESH_ONE);
    let manager = manager(&server, &store, &TestClock::at_start());

    let error = use_stored_sign_in(&manager).await.unwrap_err();

    assert!(matches!(error, StoredSignInError::Auth(_)), "{error:?}");
    assert!(store.stored().is_some());
}
