//! Sign-out.

mod support;

use seriousx_auth::{AuthError, AuthState, Offering};
use support::*;
use wiremock::MockServer;

/// Mounts the refresh request and requires that it is never sent.
async fn expect_no_refresh(server: &MockServer) {
    mount(
        server,
        TOKEN_PATH,
        "grant_type=refresh_token",
        ok(microsoft_tokens_body(REFRESH_TWO)),
        0,
    )
    .await;
}

#[tokio::test]
async fn sign_out_deletes_the_stored_token_and_drops_the_tokens() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    expect_no_refresh(&server).await;
    let store = MemoryStore::default();
    let manager = manager(&server, &store, &TestClock::at_start());
    sign_in(&manager).await;

    manager.sign_out().await.unwrap();

    assert_eq!(manager.state(), AuthState::SignedOut);
    assert_eq!(store.stored(), None);
    assert!(matches!(
        manager.streaming_token(Offering::Home).await,
        Err(AuthError::NotSignedIn)
    ));
    assert!(matches!(
        manager.msal_token().await,
        Err(AuthError::NotSignedIn)
    ));
    assert!(!manager.restore().await.unwrap());
}

#[tokio::test]
async fn sign_out_of_a_signed_out_manager_succeeds() {
    let server = MockServer::start().await;
    let store = MemoryStore::default();
    let manager = manager(&server, &store, &TestClock::at_start());

    manager.sign_out().await.unwrap();

    assert_eq!(manager.state(), AuthState::SignedOut);
    assert_eq!(store.stored(), None);
}

#[tokio::test]
async fn a_token_that_cannot_be_deleted_is_reported() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    expect_no_refresh(&server).await;
    let store = MemoryStore::default();
    let manager = manager(&server, &store, &TestClock::at_start());
    sign_in(&manager).await;
    store.fail_deletes();

    let result = manager.sign_out().await;

    assert!(matches!(result, Err(AuthError::Store(_))), "{result:?}");
    assert_eq!(manager.state(), AuthState::SignedOut);
    assert!(matches!(
        manager.web_token().await,
        Err(AuthError::NotSignedIn)
    ));
    assert_eq!(store.stored().as_deref(), Some(REFRESH_ONE));
}

#[tokio::test]
async fn leaving_drops_the_tokens_and_keeps_the_stored_one() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    expect_no_refresh(&server).await;
    let store = MemoryStore::default();
    let manager = manager(&server, &store, &TestClock::at_start());
    sign_in(&manager).await;
    let stored = store.stored();
    assert!(stored.is_some());

    manager.leave().await;

    assert_eq!(manager.state(), AuthState::SignedOut);
    assert_eq!(store.stored(), stored);
    assert!(manager.identity().is_none());
    assert!(matches!(
        manager.web_token().await,
        Err(AuthError::NotSignedIn)
    ));
}
