//! A session of Xbox Cloud Gaming, and its games, against a local server
//! (#234, #236). Every value
//! is made up.

mod support;

use std::{sync::Arc, time::Duration};

use serde_json::{Value, json};
use seriousx_auth::{AuthError, AuthState, TokenManager};
use seriousx_core::IceCandidate;
use seriousx_signalling::{
    CloudTitle, Keepalive, Queue, Session, SignallingClient, SignallingError,
};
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
    matchers::{body_partial_json, header, method, path, query_param},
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

/// Mounts the state `name`, given `times` times, before those mounted next.
async fn mount_state(server: &MockServer, name: &str, times: u64) {
    Mock::given(method("GET"))
        .and(path(format!("{SESSION}/state")))
        .respond_with(ok(state(name)))
        .up_to_n_times(times)
        .expect(times)
        .mount(server)
        .await;
}

async fn mount_wait_time(server: &MockServer, response: ResponseTemplate) {
    mount_once(server, "GET", &format!("/v1/waittime/{TITLE_ID}"), response).await;
}

async fn started_session(server: &MockServer, client: &SignallingClient) -> Session {
    mount_once(server, "POST", PLAY_PATH, started()).await;
    client.start_cloud_session(TITLE_ID).await.unwrap()
}

/// Waits for `session` with a limit of [`TIMEOUT`]. Gives what was told.
async fn wait(
    client: &SignallingClient,
    session: &Session,
    time: &TestTime,
) -> (Result<(), SignallingError>, Vec<Queue>) {
    let mut told = Vec::new();
    let result = client
        .wait_for_server(
            session,
            TITLE_ID,
            TIMEOUT,
            |duration| time.sleep(duration),
            || time.now(),
            |queue| told.push(queue),
        )
        .await;
    (result, told)
}

#[tokio::test]
async fn the_queue_is_told_once_with_its_time_and_the_limit_does_not_run_in_it() {
    let server = MockServer::start().await;
    let (client, _) = cloud_client(&server, 1).await;
    let session = started_session(&server, &client).await;
    let estimate = json!({ "estimatedTotalWaitTimeInSeconds": 240 });
    mount_wait_time(&server, ok(estimate)).await;
    // Two minutes in the queue, and then 59.5 s of the limit of 60 s.
    mount_state(&server, "WaitingForResources", 24).await;
    mount_state(&server, "Provisioning", 119).await;
    mount_state(&server, "Provisioned", 1).await;
    let time = TestTime::new();

    let (result, told) = wait(&client, &session, &time).await;

    result.unwrap();
    assert_eq!(
        told,
        [Queue::Waiting(Some(Duration::from_secs(240))), Queue::Over]
    );
    assert_eq!(time.slept(), Duration::from_millis(120_000 + 59_500));
}

#[tokio::test]
async fn the_limit_runs_once_the_queue_is_over() {
    let server = MockServer::start().await;
    let (client, _) = cloud_client(&server, 1).await;
    let session = started_session(&server, &client).await;
    mount_wait_time(&server, ResponseTemplate::new(500)).await;
    mount_state(&server, "WaitingForResources", 2).await;
    mount_state(&server, "Provisioning", 121).await;

    let (result, _) = wait(&client, &session, &TestTime::new()).await;

    assert!(
        matches!(result, Err(SignallingError::SessionTimedOut { .. })),
        "{result:?}"
    );
}

#[tokio::test]
async fn the_wait_goes_on_when_no_time_is_known() {
    for response in [
        ResponseTemplate::new(500),
        ok(json!({})),
        ok(json!({ "estimatedTotalWaitTimeInSeconds": -1 })),
        ok(json!({ "estimatedTotalWaitTimeInSeconds": 86_401 })),
    ] {
        let server = MockServer::start().await;
        let (client, _) = cloud_client(&server, 1).await;
        let session = started_session(&server, &client).await;
        mount_wait_time(&server, response).await;
        mount_state(&server, "WaitingForResources", 1).await;
        mount_state(&server, "Provisioned", 1).await;

        let (result, told) = wait(&client, &session, &TestTime::new()).await;

        result.unwrap();
        assert_eq!(told, [Queue::Waiting(None), Queue::Over]);
    }
}

#[tokio::test]
async fn the_queue_ends_after_an_hour() {
    let server = MockServer::start().await;
    let (client, _) = cloud_client(&server, 1).await;
    let session = started_session(&server, &client).await;
    mount_wait_time(&server, ResponseTemplate::new(500)).await;
    mount_state(&server, "WaitingForResources", 721).await;
    let time = TestTime::new();

    let (result, _) = wait(&client, &session, &time).await;

    assert!(
        matches!(result, Err(SignallingError::QueueTimedOut { .. })),
        "{result:?}"
    );
    assert_eq!(time.slept(), Duration::from_secs(3600));
}

/// A game of the list, with what `details` adds to its product ID.
fn listed(title_id: &str, product_id: &str, details: Value) -> Value {
    let mut all = json!({ "productId": product_id });
    for (key, value) in details.as_object().unwrap() {
        all[key] = value.clone();
    }
    json!({ "titleId": title_id, "details": all })
}

#[tokio::test]
async fn only_the_games_that_the_account_may_play_are_listed() {
    let server = MockServer::start().await;
    let (client, _) = cloud_client(&server, 1).await;
    let may = json!({ "hasEntitlement": true, "isFreeInStore": false });
    mount_once(
        &server,
        "GET",
        "/v2/titles",
        ok(json!({ "results": [
            listed("GAMEONE", "9AAA", may.clone()),
            listed("MAYNOT", "9BBB", json!({ "hasEntitlement": false, "isFreeInStore": false })),
            listed("FREE", "9CCC", json!({ "isFreeInStore": true })),
            listed("SAYSNOTHING", "9DDD", json!({})),
            listed("BAD/ID", "9EEE", may.clone()),
            listed("BADPRODUCT", "../9FFF", may.clone()),
            { "titleId": 7, "details": { "productId": "9GGG", "hasEntitlement": true } },
            { "titleId": "NODETAILS" },
            "not a game",
            listed("GAMETWO", "9hhh", may),
        ], "continuationToken": null })),
    )
    .await;

    let titles = client.cloud_titles().await.unwrap();

    let title = |title_id: &str, product_id: &str| CloudTitle {
        title_id: title_id.to_owned(),
        product_id: product_id.to_owned(),
    };
    assert_eq!(
        titles,
        [
            title("GAMEONE", "9AAA"),
            title("FREE", "9CCC"),
            title("GAMETWO", "9HHH")
        ]
    );
}

#[tokio::test]
async fn the_games_played_last_are_asked_for_by_number() {
    let server = MockServer::start().await;
    let (client, _) = cloud_client(&server, 1).await;
    Mock::given(method("GET"))
        .and(path("/v2/titles/mru"))
        .and(query_param("mr", "25"))
        .and(header("authorization", BEARER))
        .respond_with(ok(json!({ "results": [
            { "titleId": "SECOND" }, { "titleId": "BAD ID" }, {}, { "titleId": "FIRST" }
        ] })))
        .expect(1)
        .mount(&server)
        .await;

    assert_eq!(
        client.recent_cloud_titles().await.unwrap(),
        ["SECOND", "FIRST"]
    );
}

#[tokio::test]
async fn the_list_may_be_larger_than_other_answers_up_to_its_own_limit() {
    const MIB: usize = 1024 * 1024;
    let server = MockServer::start().await;
    let (client, _) = cloud_client(&server, 1).await;
    let list = |padding: usize| {
        ok(json!({
            "results": [listed("GAMEONE", "9AAA", json!({ "hasEntitlement": true }))],
            "padding": "x".repeat(padding),
        }))
    };
    mount_once(&server, "GET", "/v2/titles", list(2 * MIB)).await;
    assert_eq!(client.cloud_titles().await.unwrap().len(), 1);

    mount_once(&server, "GET", "/v2/titles", list(8 * MIB)).await;
    let error = client.cloud_titles().await.unwrap_err();
    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::ResponseTooLarge { limit, .. }) if limit == 8 * MIB
        ),
        "{error:?}"
    );
}
