//! The handling of HTTP 401 answers to a caller's request.

mod support;

use std::{
    future::ready,
    sync::atomic::{AtomicUsize, Ordering},
};

use seriousx_auth::{AuthError, AuthState, CallOutcome, Offering};
use support::*;
use wiremock::MockServer;

/// Mounts the refresh request with the answer and the number of requests
/// that the test expects.
async fn mount_refresh(server: &MockServer, response: wiremock::ResponseTemplate, times: u64) {
    mount(
        server,
        TOKEN_PATH,
        &format!("refresh_token={REFRESH_ONE}"),
        response,
        times,
    )
    .await;
}

/// The outcome of a caller's request that is rejected `rejections` times
/// and accepted after that. `calls` counts the requests.
fn outcome_after(calls: &AtomicUsize, rejections: usize) -> CallOutcome<&'static str> {
    if calls.fetch_add(1, Ordering::SeqCst) < rejections {
        CallOutcome::Unauthorized
    } else {
        CallOutcome::Done("the caller's result")
    }
}

#[tokio::test]
async fn an_accepted_call_runs_once_without_a_refresh() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    mount_refresh(&server, ok(microsoft_tokens_body(REFRESH_TWO)), 0).await;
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
    let manager = manager(&server, &MemoryStore::default(), &TestClock::at_start());
    sign_in(&manager).await;
    let calls = AtomicUsize::new(0);

    let result = manager
        .call_with_streaming_token(Offering::Home, |token| {
            assert_eq!(token.token.expose(), STREAMING_TOKEN);
            ready(outcome_after(&calls, 0))
        })
        .await;

    assert_eq!(result.unwrap(), "the caller's result");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_call_rejected_once_is_retried_after_one_refresh() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    mount_refresh(&server, ok(microsoft_tokens_body(REFRESH_TWO)), 1).await;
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
    let store = MemoryStore::default();
    let manager = manager(&server, &store, &TestClock::at_start());
    sign_in(&manager).await;
    let calls = AtomicUsize::new(0);

    let result = manager
        .call_with_streaming_token(Offering::Home, |_| ready(outcome_after(&calls, 1)))
        .await;

    assert_eq!(result.unwrap(), "the caller's result");
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(manager.state(), AuthState::SignedIn);
    assert_eq!(store.stored().as_deref(), Some(REFRESH_TWO));
}

#[tokio::test]
async fn a_call_rejected_twice_signs_out() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    mount_refresh(&server, ok(microsoft_tokens_body(REFRESH_TWO)), 1).await;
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
    let store = MemoryStore::default();
    let manager = manager(&server, &store, &TestClock::at_start());
    sign_in(&manager).await;
    let calls = AtomicUsize::new(0);

    let result = manager
        .call_with_streaming_token(Offering::Home, |_| ready(outcome_after(&calls, 2)))
        .await;

    assert!(matches!(result, Err(AuthError::Unauthorized)), "{result:?}");
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(manager.state(), AuthState::SignedOut);
    assert_eq!(store.stored(), None);
    assert!(matches!(
        manager.streaming_token(Offering::Home).await,
        Err(AuthError::NotSignedIn)
    ));
}

#[tokio::test]
async fn a_rejected_refresh_ends_the_call_without_a_retry() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    mount_refresh(&server, oauth_error("invalid_grant"), 1).await;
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
    let store = MemoryStore::default();
    let manager = manager(&server, &store, &TestClock::at_start());
    sign_in(&manager).await;
    let calls = AtomicUsize::new(0);

    let result = manager
        .call_with_streaming_token(Offering::Home, |_| ready(outcome_after(&calls, 1)))
        .await;

    assert!(
        matches!(result, Err(AuthError::RefreshRejected { .. })),
        "{result:?}"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(manager.state(), AuthState::SignedOut);
    assert_eq!(store.stored(), None);
}

#[tokio::test]
async fn the_web_token_call_is_retried_the_same_way() {
    let server = MockServer::start().await;
    mount_sign_in(&server).await;
    mount_refresh(&server, ok(microsoft_tokens_body(REFRESH_TWO)), 1).await;
    mount_chain(
        &server,
        ChainCounts {
            user: 2,
            web: 2,
            gssv: 0,
            streaming: 0,
        },
    )
    .await;
    let manager = manager(&server, &MemoryStore::default(), &TestClock::at_start());
    sign_in(&manager).await;
    let calls = AtomicUsize::new(0);

    let result = manager
        .call_with_web_token(|token| {
            assert_eq!(token.token.expose(), WEB_TOKEN);
            ready(outcome_after(&calls, 1))
        })
        .await;

    assert_eq!(result.unwrap(), "the caller's result");
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(manager.state(), AuthState::SignedIn);
}
