//! The delivery of the MSAL token during the wait for a ready session,
//! against a local server. Every value is made up.

mod support;

use std::time::Duration;

use serde_json::json;
use seriousx_auth::{AuthError, Service};
use seriousx_signalling::{Session, SignallingClient, SignallingError};
use support::{
    BEARER, CONNECT_PATH, STATE_PATH, TestTime,
    auth::{MSAL_PATH, MSAL_TOKEN, REFRESH_ONE, mount, ok},
    mount_states, mount_unauthorized, session, signed_in_client, state,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path},
};

const TIMEOUT: Duration = Duration::from_secs(60);

async fn wait(
    client: &SignallingClient,
    session: &Session,
    timeout: Duration,
) -> Result<(), SignallingError> {
    let time = TestTime::new();
    client
        .wait_until_ready(
            session,
            timeout,
            |duration| time.sleep(duration),
            || time.now(),
        )
        .await
}

/// Mounts the MSAL token request, and requires `times` requests.
async fn mount_msal(server: &MockServer, response: ResponseTemplate, times: u64) {
    mount(
        server,
        MSAL_PATH,
        &format!("refresh_token={REFRESH_ONE}"),
        response,
        times,
    )
    .await;
}

fn msal_token() -> ResponseTemplate {
    ok(json!({ "access_token": MSAL_TOKEN }))
}

/// Mounts the "connect" request with the body of the reference, and
/// requires `times` requests.
async fn mount_connect(server: &MockServer, response: ResponseTemplate, times: u64) {
    Mock::given(method("POST"))
        .and(path(CONNECT_PATH))
        .and(header("authorization", BEARER))
        .and(body_json(json!({ "userToken": MSAL_TOKEN })))
        .respond_with(response)
        .expect(times)
        .mount(server)
        .await;
}

#[tokio::test]
async fn the_token_is_sent_one_time_when_the_session_asks_for_it() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_states(
        &server,
        &[
            state("Provisioning"),
            state("ReadyToConnect"),
            state("ReadyToConnect"),
            state("Provisioned"),
        ],
    )
    .await;
    mount_msal(&server, msal_token(), 1).await;
    mount_connect(&server, ResponseTemplate::new(200), 1).await;

    wait(&client, &session, TIMEOUT).await.unwrap();
}

#[tokio::test]
async fn an_answer_without_a_body_is_accepted() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_states(&server, &[state("ReadyToConnect"), state("Provisioned")]).await;
    mount_msal(&server, msal_token(), 1).await;
    mount_connect(&server, ResponseTemplate::new(204), 1).await;

    wait(&client, &session, TIMEOUT).await.unwrap();
}

#[tokio::test]
async fn no_msal_token_is_requested_when_the_session_does_not_ask() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_states(&server, &[state("Provisioning"), state("Provisioned")]).await;
    mount_msal(&server, msal_token(), 0).await;
    mount_connect(&server, ResponseTemplate::new(200), 0).await;

    wait(&client, &session, TIMEOUT).await.unwrap();
}

#[tokio::test]
async fn a_failed_msal_token_request_ends_the_wait() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_states(&server, &[state("ReadyToConnect")]).await;
    mount_msal(&server, ResponseTemplate::new(500), 1).await;
    mount_connect(&server, ResponseTemplate::new(200), 0).await;

    let error = wait(&client, &session, TIMEOUT).await.unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::UnexpectedStatus {
                service: Service::MicrosoftLive,
                status: 500
            })
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_rejected_token_delivery_ends_the_wait() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_states(&server, &[state("ReadyToConnect")]).await;
    mount_msal(&server, msal_token(), 1).await;
    mount_connect(&server, ResponseTemplate::new(403), 1).await;

    let error = wait(&client, &session, TIMEOUT).await.unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::UnexpectedStatus {
                service: Service::XhomeStreaming,
                status: 403
            })
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn after_one_http_401_the_token_is_sent_again_with_a_new_streaming_token() {
    let server = MockServer::start().await;
    let (client, store) = signed_in_client(&server, 2).await;
    let session = session(&server, &client).await;
    mount_states(&server, &[state("ReadyToConnect"), state("Provisioned")]).await;
    mount_msal(&server, msal_token(), 1).await;
    mount_unauthorized(&server, "POST", CONNECT_PATH, 1).await;
    mount_connect(&server, ResponseTemplate::new(200), 1).await;

    wait(&client, &session, TIMEOUT).await.unwrap();

    assert!(store.stored().is_some());
}

#[tokio::test]
async fn a_session_that_stays_waiting_for_the_token_runs_into_the_time_limit() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    Mock::given(method("GET"))
        .and(path(STATE_PATH))
        .respond_with(ok(state("ReadyToConnect")))
        .expect(3)
        .mount(&server)
        .await;
    mount_msal(&server, msal_token(), 1).await;
    mount_connect(&server, ResponseTemplate::new(200), 1).await;

    let error = wait(&client, &session, Duration::from_secs(1))
        .await
        .unwrap_err();

    assert!(
        matches!(
            &error,
            SignallingError::SessionTimedOut { last_state, .. } if last_state == "ReadyToConnect"
        ),
        "{error:?}"
    );
}
