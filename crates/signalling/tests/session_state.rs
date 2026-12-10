//! The wait for a ready session against a local server. Every value is
//! made up.

mod support;

use std::time::Duration;

use serde_json::{Value, json};
use seriousx_auth::AuthError;
use seriousx_signalling::{Session, SignallingClient, SignallingError};
use support::{
    BEARER, STATE_PATH, TestTime, auth::ok, mount_states, mount_unauthorized, session,
    signed_in_client, state,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path},
};

const TIMEOUT: Duration = Duration::from_secs(60);

async fn wait(
    client: &SignallingClient,
    session: &Session,
    timeout: Duration,
    time: &TestTime,
) -> Result<(), SignallingError> {
    client
        .wait_until_ready(
            session,
            timeout,
            |duration| time.sleep(duration),
            || time.now(),
        )
        .await
}

/// Starts a session whose state requests get `responses` in order, and
/// waits for it.
async fn wait_through(responses: &[Value]) -> (Result<(), SignallingError>, TestTime) {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_states(&server, responses).await;
    let time = TestTime::new();

    let result = wait(&client, &session, TIMEOUT, &time).await;

    (result, time)
}

fn failed(error_details: Value) -> Value {
    json!({ "state": "Failed", "errorDetails": error_details })
}

#[tokio::test]
async fn a_session_is_ready_when_the_state_is_provisioned() {
    let (result, time) = wait_through(&[
        state("Provisioning"),
        state("Provisioning"),
        state("Provisioned"),
    ])
    .await;

    result.unwrap();
    assert_eq!(time.slept(), Duration::from_millis(1000));
}

#[tokio::test]
async fn a_session_that_is_ready_at_once_needs_no_wait() {
    let (result, time) = wait_through(&[state("Provisioned")]).await;

    result.unwrap();
    assert_eq!(time.slept(), Duration::ZERO);
}

#[tokio::test]
async fn the_state_request_carries_the_streaming_token() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    Mock::given(method("GET"))
        .and(path(STATE_PATH))
        .and(header("authorization", BEARER))
        .and(header("x-gssv-client", "XboxComBrowser"))
        .respond_with(ok(state("Provisioned")))
        .expect(1)
        .mount(&server)
        .await;
    let time = TestTime::new();

    wait(&client, &session, TIMEOUT, &time).await.unwrap();
}

#[tokio::test]
async fn a_state_the_client_does_not_know_is_waited_in() {
    let (result, time) = wait_through(&[
        state("WaitingForResources"),
        state("SomethingNew"),
        state("Provisioned"),
    ])
    .await;

    result.unwrap();
    assert_eq!(time.slept(), Duration::from_millis(1000));
}

#[tokio::test]
async fn a_failed_session_returns_the_code_and_the_message() {
    let details = json!({ "code": "ConsoleBusy", "message": "The console is in use." });

    let (result, _) = wait_through(&[state("Provisioning"), failed(details)]).await;

    match result.unwrap_err() {
        SignallingError::SessionFailed { code, message } => {
            assert_eq!(code.as_deref(), Some("ConsoleBusy"));
            assert_eq!(message.as_deref(), Some("The console is in use."));
        }
        error => panic!("{error:?}"),
    }
}

#[tokio::test]
async fn a_failed_session_without_details_returns_no_reason() {
    let (result, _) = wait_through(&[state("Failed")]).await;

    assert!(matches!(
        result.unwrap_err(),
        SignallingError::SessionFailed {
            code: None,
            message: None
        }
    ));
}

#[tokio::test]
async fn a_numeric_failure_code_is_kept_as_text() {
    let (result, _) = wait_through(&[failed(json!({ "code": 1234 }))]).await;

    match result.unwrap_err() {
        SignallingError::SessionFailed { code, message } => {
            assert_eq!(code.as_deref(), Some("1234"));
            assert_eq!(message, None);
        }
        error => panic!("{error:?}"),
    }
}

#[tokio::test]
async fn a_failure_reason_that_cannot_be_shown_is_left_out() {
    let over_long = "a".repeat(513);
    for details in [
        json!({ "code": "red\u{1b}[31m", "message": "line\nbreak" }),
        json!({ "code": "", "message": over_long }),
        json!({ "code": ["a"], "message": { "text": "a" } }),
    ] {
        let (result, _) = wait_through(&[failed(details.clone())]).await;

        assert!(
            matches!(
                result.unwrap_err(),
                SignallingError::SessionFailed {
                    code: None,
                    message: None
                }
            ),
            "{details}"
        );
    }
}

#[tokio::test]
async fn the_time_limit_ends_the_wait_and_names_the_last_state() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    // At 0 s, 0.5 s, 1 s, 1.5 s and 2 s.
    Mock::given(method("GET"))
        .and(path(STATE_PATH))
        .respond_with(ok(state("Provisioning")))
        .expect(5)
        .mount(&server)
        .await;
    let time = TestTime::new();

    let error = wait(&client, &session, Duration::from_secs(2), &time)
        .await
        .unwrap_err();

    match error {
        SignallingError::SessionTimedOut {
            timeout,
            last_state,
        } => {
            assert_eq!(timeout, Duration::from_secs(2));
            assert_eq!(last_state, "Provisioning");
        }
        error => panic!("{error:?}"),
    }
    assert_eq!(time.slept(), Duration::from_secs(2));
}

#[tokio::test]
async fn a_state_name_that_is_not_accepted_is_rejected() {
    for name in ["", "Not Ready", "red\u{1b}[31m"] {
        let (result, _) = wait_through(&[state(name)]).await;

        assert!(
            matches!(
                result.unwrap_err(),
                SignallingError::InvalidField { field: "state" }
            ),
            "{name:?}"
        );
    }
}

#[tokio::test]
async fn after_one_http_401_the_state_is_asked_again_with_new_tokens() {
    let server = MockServer::start().await;
    let (client, store) = signed_in_client(&server, 2).await;
    let session = session(&server, &client).await;
    mount_unauthorized(&server, "GET", STATE_PATH, 1).await;
    mount_states(&server, &[state("Provisioned")]).await;
    let time = TestTime::new();

    wait(&client, &session, TIMEOUT, &time).await.unwrap();

    assert!(store.stored().is_some());
    assert_eq!(time.slept(), Duration::ZERO);
}

#[tokio::test]
async fn another_status_ends_the_wait() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    Mock::given(method("GET"))
        .and(path(STATE_PATH))
        .respond_with(ResponseTemplate::new(404))
        .expect(1)
        .mount(&server)
        .await;
    let time = TestTime::new();

    let error = wait(&client, &session, TIMEOUT, &time).await.unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::UnexpectedStatus { status: 404, .. })
        ),
        "{error:?}"
    );
}
