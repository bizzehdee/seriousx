//! A session of Xbox Cloud Gaming against a local server (#234). Every value
//! is made up.

mod support;

use std::{sync::Arc, time::Duration};

use serde_json::{Value, json};
use seriousx_auth::{AuthError, AuthState, TokenManager};
use seriousx_core::IceCandidate;
use seriousx_signalling::{Keepalive, SignallingClient, SignallingError};
use support::{
    TestTime,
    auth::{
        ACCESS_TOKEN, GSSV_PARTY, GSSV_TOKEN, MSAL_PATH, MSAL_TOKEN, MemoryStore, REFRESH_ONE,
        STREAMING_PATH, TOKEN_PATH, TestClock, USER_NOT_AFTER, USER_PATH, USER_TOKEN,
        XSTS_NOT_AFTER, XSTS_PATH, manager, microsoft_tokens_body, mount, ok, streaming_token_body,
        xbox_token_body,
    },
    mount_unauthorized, state,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, header, method, path},
};

const BEARER: &str = "Bearer fake-cloud-token";
const PLAY_PATH: &str = "/v5/sessions/cloud/play";
const SESSION: &str = "/v5/sessions/cloud/00000000-0000-0000-0000-000000000000";
const TITLE_ID: &str = "MADEUPGAME-1_x";
const TIMEOUT: Duration = Duration::from_secs(60);

/// A cloud client whose requests go to `server`, and its token manager.
/// `runs` is how often the test expects the token chain to run.
async fn cloud_client(server: &MockServer, runs: u64) -> (SignallingClient, Arc<TokenManager>) {
    let mut cloud_token = streaming_token_body();
    cloud_token["gsToken"] = json!("fake-cloud-token");
    for (path, body_part, body) in [
        (
            TOKEN_PATH,
            "grant_type=refresh_token",
            microsoft_tokens_body(REFRESH_ONE),
        ),
        (
            USER_PATH,
            ACCESS_TOKEN,
            xbox_token_body(USER_TOKEN, USER_NOT_AFTER),
        ),
        (
            XSTS_PATH,
            GSSV_PARTY,
            xbox_token_body(GSSV_TOKEN, XSTS_NOT_AFTER),
        ),
        (STREAMING_PATH, r#""offeringId":"xgpuweb""#, cloud_token),
    ] {
        // Restoring the sign-in is a refresh, also when nothing follows it.
        let times = if path == TOKEN_PATH {
            runs.max(1)
        } else {
            runs
        };
        mount(server, path, body_part, ok(body), times).await;
    }
    let store = MemoryStore::holding(REFRESH_ONE);
    let manager = Arc::new(manager(server, &store, &TestClock::at_start()));
    assert!(manager.restore().await.unwrap());
    let client = SignallingClient::for_cloud(Arc::clone(&manager))
        .unwrap()
        .with_base_url(&server.uri())
        .unwrap();
    (client, manager)
}

/// Mounts one answer, given one time, to a request with the cloud token.
async fn mount_once(
    server: &MockServer,
    http_method: &str,
    request_path: &str,
    response: ResponseTemplate,
) {
    Mock::given(method(http_method))
        .and(path(request_path))
        .and(header("authorization", BEARER))
        .respond_with(response)
        .up_to_n_times(1)
        .expect(1)
        .mount(server)
        .await;
}

fn started() -> ResponseTemplate {
    ResponseTemplate::new(202)
        .set_body_json(json!({ "sessionPath": &SESSION[1..], "queueConfig": {} }))
}

fn reply(inner: Value) -> ResponseTemplate {
    ok(json!({ "exchangeResponse": inner.to_string(), "errorDetails": null }))
}

#[tokio::test]
async fn the_request_names_the_game_and_no_console() {
    let server = MockServer::start().await;
    let (client, _) = cloud_client(&server, 1).await;
    Mock::given(method("POST"))
        .and(path(PLAY_PATH))
        .and(header("authorization", BEARER))
        .and(body_partial_json(json!({
            "titleId": TITLE_ID,
            "serverId": "",
            "settings": { "nanoVersion": "V3;WebrtcTransport.dll", "osName": "windows" },
        })))
        .respond_with(started())
        .expect(1)
        .mount(&server)
        .await;

    let session = client.start_cloud_session(TITLE_ID).await.unwrap();

    assert_eq!(session.path(), SESSION);
}

#[tokio::test]
async fn a_title_id_that_no_path_may_hold_is_refused_before_any_request() {
    let server = MockServer::start().await;
    let (client, _) = cloud_client(&server, 0).await;

    for title_id in [
        "",
        "TWO WORDS",
        "../home/play",
        "GAME?x=1",
        "caf\u{e9}",
        &"A".repeat(65),
    ] {
        let error = client.start_cloud_session(title_id).await.unwrap_err();
        assert!(
            matches!(error, SignallingError::InvalidTitleId),
            "{title_id:?}: {error:?}"
        );
    }
}

#[tokio::test]
async fn a_whole_session_runs_on_the_path_of_the_cloud() {
    let server = MockServer::start().await;
    let (client, _) = cloud_client(&server, 1).await;
    mount(
        &server,
        MSAL_PATH,
        "refresh_token=",
        ok(json!({ "access_token": MSAL_TOKEN })),
        1,
    )
    .await;
    mount_once(&server, "POST", PLAY_PATH, started()).await;
    for name in ["ReadyToConnect", "Provisioning", "Provisioned"] {
        mount_once(&server, "GET", &format!("{SESSION}/state"), ok(state(name))).await;
    }
    let accepted = || ResponseTemplate::new(202);
    for (http_method, part, response) in [
        ("POST", "/connect", accepted()),
        ("POST", "/sdp", accepted()),
        (
            "GET",
            "/sdp",
            reply(json!({ "sdp": "v=0\r\ns=answer\r\n" })),
        ),
        ("POST", "/ice", accepted()),
        (
            "GET",
            "/ice",
            reply(json!([{
                "candidate": "a=candidate:1 1 UDP 100 198.51.100.20 9002 typ host ",
                "sdpMid": "0",
                "sdpMLineIndex": "0"
            }])),
        ),
        ("POST", "/keepalive", ResponseTemplate::new(200)),
        ("DELETE", "", accepted()),
    ] {
        mount_once(&server, http_method, &format!("{SESSION}{part}"), response).await;
    }
    let time = TestTime::new();
    let (sleep, now) = (|duration| time.sleep(duration), || time.now());

    let session = client.start_cloud_session(TITLE_ID).await.unwrap();
    client
        .wait_until_ready(&session, TIMEOUT, sleep, now)
        .await
        .unwrap();
    let answer = client
        .exchange_sdp(&session, "v=0\r\ns=offer\r\n", TIMEOUT, sleep, now)
        .await
        .unwrap();
    let local = IceCandidate {
        candidate: "candidate:1 1 udp 1 192.0.2.10 50000 typ host".to_owned(),
        sdp_mid: Some("0".to_owned()),
        sdp_m_line_index: Some(0),
        username_fragment: None,
    };
    let remote = client
        .exchange_ice(&session, &[local], TIMEOUT, sleep, now)
        .await
        .unwrap();
    let kept = client.send_keepalive(&session).await.unwrap();
    client.stop_session(session).await.unwrap();

    assert_eq!(answer, "v=0\r\ns=answer\r\n");
    assert_eq!(remote.len(), 1);
    assert_eq!(kept, Keepalive::Active);
}

#[tokio::test]
async fn a_cloud_request_rejected_twice_keeps_the_sign_in() {
    let server = MockServer::start().await;
    let (client, manager) = cloud_client(&server, 2).await;
    mount_unauthorized(&server, "POST", PLAY_PATH, 2).await;

    let error = client.start_cloud_session(TITLE_ID).await.unwrap_err();

    assert!(
        matches!(error, SignallingError::Auth(AuthError::Unauthorized)),
        "{error:?}"
    );
    assert_eq!(manager.state(), AuthState::SignedIn);
}
