//! The later start: sign-in from the stored refresh token.

mod support;

use seriousx_auth::{AuthError, AuthState, Offering};
use support::*;
use wiremock::{MockServer, ResponseTemplate};

/// Mounts the refresh request for the stored token `REFRESH_ONE`.
async fn mount_refresh(server: &MockServer, response: ResponseTemplate, times: u64) {
    mount(
        server,
        TOKEN_PATH,
        &format!("refresh_token={REFRESH_ONE}"),
        response,
        times,
    )
    .await;
}

#[tokio::test]
async fn an_empty_store_leaves_the_user_signed_out() {
    let server = MockServer::start().await;
    mount(
        &server,
        TOKEN_PATH,
        "",
        ok(microsoft_tokens_body(REFRESH_TWO)),
        0,
    )
    .await;
    let manager = manager(&server, &MemoryStore::default(), &TestClock::at_start());

    assert!(!manager.restore().await.unwrap());
    assert_eq!(manager.state(), AuthState::SignedOut);
}

#[tokio::test]
async fn a_stored_token_signs_in_without_a_device_code() {
    let server = MockServer::start().await;
    mount(&server, DEVICE_CODE_PATH, "", ok(device_code_body()), 0).await;
    mount_refresh(&server, ok(microsoft_tokens_body(REFRESH_TWO)), 1).await;
    mount_chain(
        &server,
        ChainCounts {
            user: 1,
            web: 0,
            gssv: 1,
            streaming: 1,
        },
    )
    .await;
    let store = MemoryStore::holding(REFRESH_ONE);
    let manager = manager(&server, &store, &TestClock::at_start());

    assert!(manager.restore().await.unwrap());

    assert_eq!(manager.state(), AuthState::SignedIn);
    assert_eq!(store.stored().as_deref(), Some(REFRESH_TWO));
    let streaming = manager.streaming_token(Offering::Home).await.unwrap();
    assert_eq!(streaming.token.expose(), STREAMING_TOKEN);
}

#[tokio::test]
async fn a_rejected_stored_token_is_deleted() {
    let server = MockServer::start().await;
    mount_refresh(&server, oauth_error("invalid_grant"), 1).await;
    let store = MemoryStore::holding(REFRESH_ONE);
    let manager = manager(&server, &store, &TestClock::at_start());

    let result = manager.restore().await;

    assert!(
        matches!(result, Err(AuthError::RefreshRejected { .. })),
        "{result:?}"
    );
    assert_eq!(manager.state(), AuthState::SignedOut);
    assert_eq!(store.stored(), None);
}

#[tokio::test]
async fn a_failure_that_is_no_rejection_keeps_the_stored_token() {
    let server = MockServer::start().await;
    mount_refresh(&server, ResponseTemplate::new(503), 1).await;
    let store = MemoryStore::holding(REFRESH_ONE);
    let manager = manager(&server, &store, &TestClock::at_start());

    let result = manager.restore().await;

    assert!(
        matches!(result, Err(AuthError::UnexpectedStatus { status: 503, .. })),
        "{result:?}"
    );
    assert_eq!(manager.state(), AuthState::SignedOut);
    assert_eq!(store.stored().as_deref(), Some(REFRESH_ONE));
    assert!(matches!(
        manager.web_token().await,
        Err(AuthError::NotSignedIn)
    ));
}

#[tokio::test]
async fn a_store_that_cannot_be_read_is_an_error() {
    let server = MockServer::start().await;
    let store = MemoryStore::holding(REFRESH_ONE);
    store.fail_loads();
    let manager = manager(&server, &store, &TestClock::at_start());

    let result = manager.restore().await;

    assert!(matches!(result, Err(AuthError::Store(_))), "{result:?}");
    assert_eq!(manager.state(), AuthState::SignedOut);
}

#[tokio::test]
async fn a_signed_in_manager_is_left_as_it_is() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    mount(
        &server,
        TOKEN_PATH,
        "grant_type=refresh_token",
        ok(microsoft_tokens_body(REFRESH_TWO)),
        0,
    )
    .await;
    let store = MemoryStore::default();
    let manager = manager(&server, &store, &TestClock::at_start());
    sign_in(&manager).await;

    assert!(manager.restore().await.unwrap());

    assert_eq!(manager.state(), AuthState::SignedIn);
    assert_eq!(store.stored().as_deref(), Some(REFRESH_ONE));
}
