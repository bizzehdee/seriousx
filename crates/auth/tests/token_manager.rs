//! `TokenManager` against a local server, with a store in memory and a clock the test moves.

mod support;

use std::time::Duration;

use seriousx_auth::{AuthError, AuthState, Offering};
use support::*;
use wiremock::MockServer;

const NO_CHAIN: ChainCounts = ChainCounts {
    user: 0,
    web: 0,
    gssv: 0,
    streaming: 0,
};

#[tokio::test]
async fn before_sign_in_every_token_call_reports_not_signed_in() {
    let server = MockServer::start().await;
    let manager = manager(&server, &MemoryStore::default(), &TestClock::at_start());

    assert_eq!(manager.state(), AuthState::SignedOut);
    assert!(matches!(
        manager.web_token().await,
        Err(AuthError::NotSignedIn)
    ));
    assert!(matches!(
        manager.streaming_token(Offering::Home).await,
        Err(AuthError::NotSignedIn)
    ));
    assert!(matches!(
        manager.msal_token().await,
        Err(AuthError::NotSignedIn)
    ));
}

#[tokio::test]
async fn sign_in_moves_through_the_states_and_saves_the_refresh_token() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    let (store, clock) = (MemoryStore::default(), TestClock::at_start());
    let manager = manager(&server, &store, &clock);

    let code = manager.start_sign_in().await.unwrap();
    assert_eq!(
        manager.state(),
        AuthState::AwaitingUser {
            url: "https://login.example.test/device".to_owned(),
            code: "ABCD1234".to_owned(),
            expires_at: clock.now() + CODE_LIFETIME,
        }
    );
    assert_eq!(store.stored(), None);

    manager.complete_sign_in(&code, no_wait).await.unwrap();
    assert_eq!(manager.state(), AuthState::SignedIn);
    assert_eq!(store.stored().as_deref(), Some(REFRESH_ONE));
}

#[tokio::test]
async fn a_declined_sign_in_sets_failed_and_saves_nothing() {
    let server = MockServer::start().await;
    mount(
        &server,
        DEVICE_CODE_PATH,
        "client_id",
        ok(device_code_body()),
        1,
    )
    .await;
    mount(
        &server,
        TOKEN_PATH,
        "device_code=",
        oauth_error("authorization_declined"),
        1,
    )
    .await;
    let store = MemoryStore::default();
    let manager = manager(&server, &store, &TestClock::at_start());

    let code = manager.start_sign_in().await.unwrap();
    let result = manager.complete_sign_in(&code, no_wait).await;

    assert!(
        matches!(result, Err(AuthError::SignInDeclined)),
        "{result:?}"
    );
    assert_eq!(manager.state(), AuthState::Failed);
    assert_eq!(store.stored(), None);
}

#[tokio::test]
async fn a_sign_in_that_cannot_be_saved_fails() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    let store = MemoryStore::default();
    store.fail_saves();
    let manager = manager(&server, &store, &TestClock::at_start());

    let code = manager.start_sign_in().await.unwrap();
    let result = manager.complete_sign_in(&code, no_wait).await;

    assert!(matches!(result, Err(AuthError::Store(_))), "{result:?}");
    assert_eq!(manager.state(), AuthState::Failed);
    assert!(matches!(
        manager.web_token().await,
        Err(AuthError::NotSignedIn)
    ));
}

#[tokio::test]
async fn a_held_token_is_returned_without_a_request() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    mount_chain(
        &server,
        ChainCounts {
            user: 1,
            web: 1,
            gssv: 1,
            streaming: 1,
        },
    )
    .await;
    let manager = manager(&server, &MemoryStore::default(), &TestClock::at_start());
    sign_in(&manager).await;

    for _ in 0..2 {
        let streaming = manager.streaming_token(Offering::Home).await.unwrap();
        assert_eq!(streaming.token.expose(), STREAMING_TOKEN);
        let web = manager.web_token().await.unwrap();
        assert_eq!(web.token.expose(), WEB_TOKEN);
    }
}

#[tokio::test]
async fn an_expired_streaming_token_is_requested_again_and_nothing_else() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    mount_chain(
        &server,
        ChainCounts {
            user: 1,
            web: 0,
            gssv: 1,
            streaming: 2,
        },
    )
    .await;
    let clock = TestClock::at_start();
    let manager = manager(&server, &MemoryStore::default(), &clock);
    sign_in(&manager).await;

    manager.streaming_token(Offering::Home).await.unwrap();
    clock.advance(STREAMING_LIFETIME);
    manager.streaming_token(Offering::Home).await.unwrap();
}

#[tokio::test]
async fn a_token_in_its_last_minute_is_requested_again() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    mount_chain(
        &server,
        ChainCounts {
            user: 1,
            web: 0,
            gssv: 1,
            streaming: 2,
        },
    )
    .await;
    let clock = TestClock::at_start();
    let manager = manager(&server, &MemoryStore::default(), &clock);
    sign_in(&manager).await;
    manager.streaming_token(Offering::Home).await.unwrap();

    // Two minutes before the expiry the held token is still used.
    clock.advance(STREAMING_LIFETIME - Duration::from_secs(120));
    manager.streaming_token(Offering::Home).await.unwrap();

    // Thirty seconds before the expiry it is not.
    clock.advance(Duration::from_secs(90));
    manager.streaming_token(Offering::Home).await.unwrap();
}

#[tokio::test]
async fn expired_tokens_are_renewed_from_the_refresh_token() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    mount(
        &server,
        TOKEN_PATH,
        &format!("refresh_token={REFRESH_ONE}"),
        ok(microsoft_tokens_body(REFRESH_TWO)),
        1,
    )
    .await;
    mount_chain(
        &server,
        ChainCounts {
            user: 2,
            web: 0,
            gssv: 2,
            streaming: 2,
        },
    )
    .await;
    mount(
        &server,
        MSAL_PATH,
        &format!("refresh_token={REFRESH_TWO}"),
        ok(serde_json::json!({ "access_token": MSAL_TOKEN })),
        1,
    )
    .await;
    let (store, clock) = (MemoryStore::default(), TestClock::at_start());
    let manager = manager(&server, &store, &clock);
    sign_in(&manager).await;
    manager.streaming_token(Offering::Home).await.unwrap();

    clock.advance(FIVE_DAYS);
    manager.streaming_token(Offering::Home).await.unwrap();

    assert_eq!(store.stored().as_deref(), Some(REFRESH_TWO));
    assert_eq!(manager.state(), AuthState::SignedIn);
    // The MSAL request uses the refresh token of the refresh answer.
    assert_eq!(
        manager.msal_token().await.unwrap().token.expose(),
        MSAL_TOKEN
    );
}

#[tokio::test]
async fn a_rejected_refresh_signs_out_and_empties_the_store() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    mount(
        &server,
        TOKEN_PATH,
        "grant_type=refresh_token",
        oauth_error("invalid_grant"),
        1,
    )
    .await;
    mount_chain(&server, NO_CHAIN).await;
    let (store, clock) = (MemoryStore::default(), TestClock::at_start());
    let manager = manager(&server, &store, &clock);
    sign_in(&manager).await;
    clock.advance(FIVE_DAYS);

    let result = manager.streaming_token(Offering::Home).await;

    assert!(
        matches!(&result, Err(AuthError::RefreshRejected { code }) if code == "invalid_grant"),
        "{result:?}"
    );
    assert_eq!(manager.state(), AuthState::SignedOut);
    assert_eq!(store.stored(), None);
    assert!(matches!(
        manager.web_token().await,
        Err(AuthError::NotSignedIn)
    ));
}

#[tokio::test]
async fn every_msal_call_sends_a_request() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    mount(
        &server,
        MSAL_PATH,
        &format!("refresh_token={REFRESH_ONE}"),
        ok(serde_json::json!({ "access_token": MSAL_TOKEN })),
        2,
    )
    .await;
    let manager = manager(&server, &MemoryStore::default(), &TestClock::at_start());
    sign_in(&manager).await;

    manager.msal_token().await.unwrap();
    manager.msal_token().await.unwrap();
}

#[tokio::test]
async fn the_web_token_says_whose_sign_in_it_is() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    let mut body = xbox_token_body(WEB_TOKEN, XSTS_NOT_AFTER);
    let claims = &mut body["DisplayClaims"]["xui"][0];
    claims["xid"] = "2533274800000000".into();
    claims["gtg"] = "Player".into();
    mount(
        &server,
        USER_PATH,
        ACCESS_TOKEN,
        ok(xbox_token_body(USER_TOKEN, USER_NOT_AFTER)),
        1,
    )
    .await;
    mount(&server, XSTS_PATH, WEB_PARTY, ok(body), 1).await;
    let manager = manager(&server, &MemoryStore::default(), &TestClock::at_start());
    sign_in(&manager).await;
    assert!(manager.identity().is_none());

    manager.web_token().await.unwrap();

    let identity = manager.identity().unwrap();
    assert_eq!(identity.xuid, "2533274800000000");
    assert_eq!(identity.gamertag.as_deref(), Some("Player"));

    manager.sign_out().await.unwrap();
    assert!(manager.identity().is_none());
}
