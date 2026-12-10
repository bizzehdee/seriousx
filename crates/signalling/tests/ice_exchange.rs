//! The exchange of ICE candidates against a local server. Every value is
//! made up; the addresses are from the ranges reserved for documentation.

mod support;

use std::time::Duration;

use serde_json::{Value, json};
use seriousx_auth::{AuthError, Service};
use seriousx_core::IceCandidate;
use seriousx_signalling::{Session, SignallingClient, SignallingError};
use support::{BEARER, ICE_PATH, TestTime, session, signed_in_client};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path},
};

const TIMEOUT: Duration = Duration::from_secs(10);
const LOCAL_ONE: &str = "candidate:1 1 udp 2113937151 192.0.2.10 50000 typ host";
const LOCAL_TWO: &str = "candidate:2 1 udp 2113937150 2001:db8::10 50001 typ host";
const REMOTE_ONE: &str = "a=candidate:1 1 UDP 100 198.51.100.20 9002 typ host ";
const REMOTE_TWO: &str = "a=candidate:2 1 UDP 1 203.0.113.30 49152 typ srflx ";

fn local(candidate: &str, username_fragment: Option<&str>) -> IceCandidate {
    IceCandidate {
        candidate: candidate.to_owned(),
        sdp_mid: Some("0".to_owned()),
        sdp_m_line_index: Some(0),
        username_fragment: username_fragment.map(str::to_owned),
    }
}

fn remote(candidate: &str) -> IceCandidate {
    IceCandidate {
        candidate: candidate.to_owned(),
        sdp_mid: Some("0".to_owned()),
        sdp_m_line_index: Some(0),
        username_fragment: None,
    }
}

async fn exchange(
    client: &SignallingClient,
    session: &Session,
    time: &TestTime,
    timeout: Duration,
) -> Result<Vec<IceCandidate>, SignallingError> {
    let candidates = [local(LOCAL_ONE, Some("abcd")), local(LOCAL_TWO, None)];
    client
        .exchange_ice(
            session,
            &candidates,
            timeout,
            |duration| time.sleep(duration),
            || time.now(),
        )
        .await
}

/// Mounts the request that sends the two candidates of `exchange`, each as
/// a JSON text in the form of the reference, and requires `times` requests.
async fn mount_send(server: &MockServer, response: ResponseTemplate, times: u64) {
    let body = json!({ "candidates": [
        format!(r#"{{"candidate":"{LOCAL_ONE}","sdpMid":"0","sdpMLineIndex":0,"usernameFragment":"abcd"}}"#),
        format!(r#"{{"candidate":"{LOCAL_TWO}","sdpMid":"0","sdpMLineIndex":0,"usernameFragment":null}}"#),
    ] });
    Mock::given(method("POST"))
        .and(path(ICE_PATH))
        .and(header("authorization", BEARER))
        .and(body_json(body))
        .respond_with(response)
        .expect(times)
        .mount(server)
        .await;
}

/// Mounts one answer to the request for the console's candidates for each
/// entry of `responses`, given in that order, one time each.
async fn mount_replies(server: &MockServer, responses: Vec<ResponseTemplate>) {
    for response in responses {
        Mock::given(method("GET"))
            .and(path(ICE_PATH))
            .and(header("authorization", BEARER))
            .respond_with(response)
            .up_to_n_times(1)
            .expect(1)
            .mount(server)
            .await;
    }
}

fn not_yet() -> ResponseTemplate {
    ResponseTemplate::new(204)
}

/// A reply whose exchange response is `inner`, as a JSON text.
fn reply(inner: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({ "exchangeResponse": inner.to_string() }))
}

async fn started(times_sent: u64) -> (MockServer, SignallingClient, Session) {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_send(&server, ResponseTemplate::new(200), times_sent).await;
    (server, client, session)
}

#[tokio::test]
async fn the_candidates_are_sent_and_the_console_candidates_are_returned() {
    let (server, client, session) = started(1).await;
    let console = reply(json!([
        { "candidate": REMOTE_ONE, "sdpMid": "0", "sdpMLineIndex": 0, "messageType": "iceCandidate" },
        { "candidate": REMOTE_TWO, "sdpMid": 0, "sdpMLineIndex": "0" },
    ]));
    mount_replies(&server, vec![not_yet(), not_yet(), console]).await;
    let time = TestTime::new();

    let candidates = exchange(&client, &session, &time, TIMEOUT).await.unwrap();

    assert_eq!(candidates, [remote(REMOTE_ONE), remote(REMOTE_TWO)]);
    assert_eq!(time.slept(), Duration::from_secs(2));
}

#[tokio::test]
async fn the_end_marker_is_left_out() {
    let (server, client, session) = started(1).await;
    let console = reply(json!([
        { "candidate": REMOTE_ONE, "sdpMid": "0", "sdpMLineIndex": 0 },
        { "candidate": "a=end-of-candidates", "sdpMid": "0", "sdpMLineIndex": 0 },
    ]));
    mount_replies(&server, vec![console]).await;
    let time = TestTime::new();

    let candidates = exchange(&client, &session, &time, TIMEOUT).await.unwrap();

    assert_eq!(candidates, [remote(REMOTE_ONE)]);
}

#[tokio::test]
async fn a_candidate_without_indexes_is_accepted() {
    let (server, client, session) = started(1).await;
    mount_replies(&server, vec![reply(json!([{ "candidate": REMOTE_ONE }]))]).await;
    let time = TestTime::new();

    let candidates = exchange(&client, &session, &time, TIMEOUT).await.unwrap();

    assert_eq!(
        candidates,
        [IceCandidate {
            candidate: REMOTE_ONE.to_owned(),
            sdp_mid: None,
            sdp_m_line_index: None,
            username_fragment: None,
        }]
    );
}

#[tokio::test]
async fn the_wait_ends_at_the_time_limit() {
    let (server, client, session) = started(1).await;
    mount_replies(&server, vec![not_yet(), not_yet(), not_yet()]).await;
    let time = TestTime::new();

    let error = exchange(&client, &session, &time, Duration::from_secs(2))
        .await
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "the console sent no ICE candidates within 2 seconds"
    );
    assert_eq!(time.slept(), Duration::from_secs(2));
}

#[tokio::test]
async fn a_rejected_request_ends_the_exchange() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_send(&server, ResponseTemplate::new(400), 1).await;
    let time = TestTime::new();

    let error = exchange(&client, &session, &time, TIMEOUT)
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::UnexpectedStatus {
                service: Service::XhomeStreaming,
                status: 400
            })
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_reply_that_is_not_a_candidate_list_is_refused() {
    let too_many: Vec<Value> = (0..65)
        .map(|_| json!({ "candidate": REMOTE_ONE }))
        .collect();
    for (inner, field) in [
        (json!({ "candidate": REMOTE_ONE }), "exchangeResponse"),
        (json!([{ "sdpMid": "0" }]), "exchangeResponse"),
        (json!(too_many), "exchangeResponse"),
        (json!([{ "candidate": "" }]), "candidate"),
        (
            json!([{ "candidate": "a=candidate:1\u{1b}[2J" }]),
            "candidate",
        ),
        (json!([{ "candidate": "c".repeat(513) }]), "candidate"),
        (
            json!([{ "candidate": REMOTE_ONE, "sdpMid": "0 1" }]),
            "sdpMid",
        ),
        (
            json!([{ "candidate": REMOTE_ONE, "sdpMid": [0] }]),
            "sdpMid",
        ),
        (
            json!([{ "candidate": REMOTE_ONE, "sdpMLineIndex": -1 }]),
            "sdpMLineIndex",
        ),
        (
            json!([{ "candidate": REMOTE_ONE, "sdpMLineIndex": "x" }]),
            "sdpMLineIndex",
        ),
    ] {
        let (server, client, session) = started(1).await;
        mount_replies(&server, vec![reply(inner.clone())]).await;
        let time = TestTime::new();

        let error = exchange(&client, &session, &time, TIMEOUT)
            .await
            .unwrap_err();

        assert!(
            matches!(error, SignallingError::InvalidField { field: found } if found == field),
            "{field}: {error:?}"
        );
    }
}
