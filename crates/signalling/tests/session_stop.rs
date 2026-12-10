//! The stop request against a local server. Every value is made up.

mod support;

use seriousx_auth::AuthError;
use seriousx_signalling::SignallingError;
use support::{BEARER, SESSION_PATH, mount_unauthorized, session, signed_in_client};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path},
};

async fn mount_stop(server: &MockServer, status: u16, times: u64) {
    Mock::given(method("DELETE"))
        .and(path(SESSION_PATH))
        .and(header("authorization", BEARER))
        .and(header("x-gssv-client", "XboxComBrowser"))
        .respond_with(ResponseTemplate::new(status))
        .expect(times)
        .mount(server)
        .await;
}

#[tokio::test]
async fn the_session_path_is_deleted_with_the_streaming_token() {
    for status in [200, 202, 204] {
        let server = MockServer::start().await;
        let (client, _) = signed_in_client(&server, 1).await;
        let session = session(&server, &client).await;
        mount_stop(&server, status, 1).await;

        client.stop_session(session).await.unwrap();
    }
}

#[tokio::test]
async fn after_one_http_401_the_request_is_sent_again_with_new_tokens() {
    let server = MockServer::start().await;
    let (client, store) = signed_in_client(&server, 2).await;
    let session = session(&server, &client).await;
    mount_unauthorized(&server, "DELETE", SESSION_PATH, 1).await;
    mount_stop(&server, 200, 1).await;

    client.stop_session(session).await.unwrap();

    assert!(store.stored().is_some());
}

#[tokio::test]
async fn another_status_is_reported() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_stop(&server, 404, 1).await;

    let error = client.stop_session(session).await.unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::UnexpectedStatus { status: 404, .. })
        ),
        "{error:?}"
    );
}
