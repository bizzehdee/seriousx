//! The session start request against a local server. Every value is made up.

mod support;

use serde_json::{Value, json};
use seriousx_auth::AuthError;
use seriousx_signalling::SignallingError;
use support::{
    BEARER, SERVER_ID, SESSION_PATH, auth::ok, console, mount_unauthorized, signed_in_client,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path},
};

const PLAY_PATH: &str = "/v5/sessions/home/play";

fn started(session_path: &str) -> Value {
    json!({
        "sessionId": "00000000-0000-0000-0000-000000000000",
        "sessionPath": session_path,
        "state": "Provisioning"
    })
}

async fn mount_play(server: &MockServer, response: ResponseTemplate, times: u64) {
    Mock::given(method("POST"))
        .and(path(PLAY_PATH))
        .and(header("authorization", BEARER))
        .respond_with(response)
        .expect(times)
        .mount(server)
        .await;
}

#[tokio::test]
async fn the_request_has_the_body_of_the_reference_with_the_server_id() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let console = console(&server, &client).await;
    Mock::given(method("POST"))
        .and(path(PLAY_PATH))
        .and(body_json(json!({
            "clientSessionId": "",
            "titleId": "",
            "systemUpdateGroup": "",
            "settings": {
                "nanoVersion": "V3;WebrtcTransport.dll",
                "enableOptionalDataCollection": false,
                "enableTextToSpeech": false,
                "highContrast": 0,
                "locale": "en-US",
                "useIceConnection": false,
                "timezoneOffsetMinutes": 120,
                "sdkType": "web",
                "osName": "windows"
            },
            "serverId": SERVER_ID,
            "fallbackRegionNames": []
        })))
        .respond_with(ok(started(
            "v5/sessions/home/00000000-0000-0000-0000-000000000000",
        )))
        .expect(1)
        .mount(&server)
        .await;

    let session = client.start_session(&console).await.unwrap();

    assert_eq!(session.path(), SESSION_PATH);
    let requests = server.received_requests().await.unwrap();
    let request = requests
        .iter()
        .find(|request| request.url.path() == PLAY_PATH)
        .unwrap();
    let value = |name: &str| request.headers.get(name).unwrap().to_str().unwrap();
    assert_eq!(value("authorization"), BEARER);
    assert_eq!(value("x-gssv-client"), "XboxComBrowser");
    assert_eq!(request.headers.get_all("content-type").iter().count(), 1);
    assert_eq!(value("content-type"), "application/json");
}

#[tokio::test]
async fn a_session_path_that_is_not_accepted_is_rejected() {
    for session_path in [
        "v5/sessions/../../other",
        "https://other.example.test/v5",
        "",
    ] {
        let server = MockServer::start().await;
        let (client, _) = signed_in_client(&server, 1).await;
        let console = console(&server, &client).await;
        mount_play(&server, ok(started(session_path)), 1).await;

        let error = client.start_session(&console).await.unwrap_err();

        assert!(
            matches!(
                error,
                SignallingError::InvalidField {
                    field: "sessionPath"
                }
            ),
            "{session_path:?}: {error:?}"
        );
    }
}

#[tokio::test]
async fn a_response_without_a_session_path_is_an_error() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let console = console(&server, &client).await;
    mount_play(&server, ok(json!({ "state": "Provisioning" })), 1).await;

    let error = client.start_session(&console).await.unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::InvalidResponse { .. })
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn after_one_http_401_the_request_is_sent_again_with_new_tokens() {
    let server = MockServer::start().await;
    let (client, store) = signed_in_client(&server, 2).await;
    let console = console(&server, &client).await;
    mount_unauthorized(&server, "POST", PLAY_PATH, 1).await;
    mount_play(
        &server,
        ok(started(
            "v5/sessions/home/00000000-0000-0000-0000-000000000000",
        )),
        1,
    )
    .await;

    client.start_session(&console).await.unwrap();

    assert!(store.stored().is_some());
}

#[tokio::test]
async fn another_status_is_reported() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let console = console(&server, &client).await;
    mount_play(&server, ResponseTemplate::new(404), 1).await;

    let error = client.start_session(&console).await.unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::UnexpectedStatus { status: 404, .. })
        ),
        "{error:?}"
    );
}
