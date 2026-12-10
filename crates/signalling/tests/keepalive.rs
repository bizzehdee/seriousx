//! The keepalive request against a local server. Every value is made up.

mod support;

use std::time::Duration;

use serde_json::json;
use seriousx_auth::AuthError;
use seriousx_signalling::{KEEPALIVE_INTERVAL, Keepalive, SignallingError};
use support::{BEARER, KEEPALIVE_PATH, session, signed_in_client};
use wiremock::{
    Mock, MockServer, Request, ResponseTemplate,
    matchers::{header, method, path},
};

/// Mounts the keepalive request, which must have an empty body, and
/// requires one request.
async fn mount_keepalive(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(KEEPALIVE_PATH))
        .and(header("authorization", BEARER))
        .and(|request: &Request| request.body.is_empty())
        .respond_with(response)
        .expect(1)
        .mount(server)
        .await;
}

async fn keepalive(response: ResponseTemplate) -> Result<Keepalive, SignallingError> {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_keepalive(&server, response).await;

    client.send_keepalive(&session).await
}

#[test]
fn the_interval_is_that_of_the_reference() {
    assert_eq!(KEEPALIVE_INTERVAL, Duration::from_secs(30));
}

#[tokio::test]
async fn a_success_means_that_the_session_is_active() {
    for response in [
        ResponseTemplate::new(200),
        ResponseTemplate::new(204),
        ResponseTemplate::new(200).set_body_json(json!({})),
        ResponseTemplate::new(200).set_body_json(json!({ "code": "Other" })),
        ResponseTemplate::new(200).set_body_json(json!({ "code": 7 })),
    ] {
        assert_eq!(keepalive(response).await.unwrap(), Keepalive::Active);
    }
}

#[tokio::test]
async fn either_code_of_the_reference_means_that_the_session_has_ended() {
    for (status, code) in [
        (404, "SessionNotFound"),
        (400, "SessionNotActive"),
        (200, "SessionNotActive"),
    ] {
        let response = ResponseTemplate::new(status).set_body_json(json!({ "code": code }));

        assert_eq!(keepalive(response).await.unwrap(), Keepalive::Ended);
    }
}

#[tokio::test]
async fn a_failure_without_one_of_the_codes_is_an_error() {
    for response in [
        ResponseTemplate::new(500),
        ResponseTemplate::new(404).set_body_json(json!({ "code": "Other" })),
    ] {
        let error = keepalive(response).await.unwrap_err();

        assert!(
            matches!(
                error,
                SignallingError::Auth(AuthError::UnexpectedStatus { .. })
            ),
            "{error:?}"
        );
    }
}
