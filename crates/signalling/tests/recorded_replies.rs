//! The replies of the real streaming service and of a real console, read by
//! the client.
//!
//! The SDP and ICE fixtures are the bodies that the streaming service sent
//! on 2026-12-10. Every network address, the ICE user name and password, the
//! certificate fingerprint and the other values of that one session are
//! replaced with made-up ones.
//!
//! The console list, session start and session state fixtures are the
//! bodies it sent on 2026-12-12, saved by `seriousx record --capture`. The
//! console's name, its server ID and the session ID are replaced with
//! made-up ones. That session went from `Provisioning` to `Provisioned`
//! with no `ReadyToConnect`, so it asked for no MSAL token.

mod support;

use std::{path::Path, time::Duration};

use seriousx_core::IceCandidate;
use support::{
    CONSOLES_PATH, ICE_PATH, PLAY_PATH, SDP_PATH, SERVER_ID, SESSION_PATH, STATE_PATH, TestTime,
    auth::assert_no_token_in_fixtures, session, signed_in_client,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

const SDP_REPLY: &str = include_str!("fixtures/sdp-answer.json");
const ICE_REPLY: &str = include_str!("fixtures/ice-candidates.json");
const CONSOLE_LIST_REPLY: &str = include_str!("fixtures/console-list.json");
const SESSION_START_REPLY: &str = include_str!("fixtures/session-start.json");
const PROVISIONING_REPLY: &str = include_str!("fixtures/session-state-provisioning.json");
const PROVISIONED_REPLY: &str = include_str!("fixtures/session-state-provisioned.json");
const TIMEOUT: Duration = Duration::from_secs(30);

/// Mounts the request that sends something at `at`, and `reply` as the
/// console's part.
async fn mount_exchange(server: &MockServer, at: &str, reply: &str) {
    Mock::given(method("POST"))
        .and(path(at))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path(at))
        .respond_with(ResponseTemplate::new(200).set_body_raw(reply, "application/json"))
        .expect(1)
        .mount(server)
        .await;
}

fn candidate(candidate: &str, mid: &str) -> IceCandidate {
    IceCandidate {
        candidate: candidate.to_owned(),
        sdp_mid: Some(mid.to_owned()),
        sdp_m_line_index: Some(0),
        username_fragment: None,
    }
}

#[tokio::test]
async fn the_recorded_answer_of_a_console_is_read() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_exchange(&server, SDP_PATH, SDP_REPLY).await;
    let time = TestTime::new();

    let sdp = client
        .exchange_sdp(
            &session,
            "v=0\r\ns=offer\r\n",
            TIMEOUT,
            |duration| time.sleep(duration),
            || time.now(),
        )
        .await
        .unwrap();

    assert!(sdp.starts_with("v=0\r\no=- 1000000000000000001 2 IN IP4 127.0.0.1\r\n"));
    assert!(sdp.ends_with("a=max-message-size:262144\r\n"));
    let sections: Vec<&str> = sdp.lines().filter(|line| line.starts_with("m=")).collect();
    assert_eq!(
        sections,
        [
            "m=audio 9 UDP/TLS/RTP/SAVPF 111",
            "m=video 9 UDP/TLS/RTP/SAVPF 127 121 125 107 108 109 124 120 123 119 35 36",
            "m=application 9 UDP/DTLS/SCTP webrtc-datachannel",
        ]
    );
    assert_eq!(sdp.matches("a=setup:passive\r\n").count(), 3);
}

#[tokio::test]
async fn the_recorded_candidates_of_a_console_are_read() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_exchange(&server, ICE_PATH, ICE_REPLY).await;
    let time = TestTime::new();
    let local = candidate(
        "candidate:1 1 udp 2113937151 192.0.2.20 50000 typ host",
        "0",
    );

    let candidates = client
        .exchange_ice(
            &session,
            &[local],
            TIMEOUT,
            |duration| time.sleep(duration),
            || time.now(),
        )
        .await
        .unwrap();

    // The console's own three candidates carry the first mid of the offer.
    // The service adds two in the form of an SDP line, and the end marker,
    // which the client drops.
    assert_eq!(
        candidates,
        [
            candidate(
                "candidate:1000000001 1 udp 2122194687 192.0.2.10 9002 typ host generation 0 ufrag MdUp network-id 1",
                "EcH"
            ),
            candidate(
                "candidate:1000000002 1 udp 2122255103 2001::4136:e378:8000:63bf:3fff:fdd2 9002 typ host generation 0 ufrag MdUp network-id 4 network-cost 50",
                "EcH"
            ),
            candidate(
                "candidate:1000000003 1 udp 1685987071 203.0.113.30 9002 typ srflx raddr 192.0.2.10 rport 9002 generation 0 ufrag MdUp network-id 1",
                "EcH"
            ),
            candidate("a=candidate:1 1 UDP 100 192.0.2.10 9002 typ host ", "0"),
            candidate(
                "a=candidate:2 1 UDP 1 2001:0:4136:e378:8000:63bf:3fff:fdd2 9002 typ host ",
                "0"
            ),
        ]
    );
}

fn recorded(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body, "application/json")
}

#[tokio::test]
async fn a_recorded_console_list_session_start_and_wait_are_read() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    Mock::given(method("GET"))
        .and(path(CONSOLES_PATH))
        .respond_with(recorded(CONSOLE_LIST_REPLY))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(PLAY_PATH))
        .respond_with(recorded(SESSION_START_REPLY))
        .expect(1)
        .mount(&server)
        .await;
    // The session was provisioning for ten polls before it was ready.
    Mock::given(method("GET"))
        .and(path(STATE_PATH))
        .respond_with(recorded(PROVISIONING_REPLY))
        .up_to_n_times(10)
        .expect(10)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(STATE_PATH))
        .respond_with(recorded(PROVISIONED_REPLY))
        .expect(1)
        .mount(&server)
        .await;
    let time = TestTime::new();

    let mut list = client.consoles().await.unwrap();
    let console = list.consoles.remove(0);
    let session = client.start_session(&console).await.unwrap();
    client
        .wait_until_ready(&session, TIMEOUT, |d| time.sleep(d), || time.now())
        .await
        .unwrap();

    assert!(list.consoles.is_empty());
    assert!(!list.more_available);
    assert_eq!(console.name(), "Made-up console");
    assert_eq!(console.server_id(), SERVER_ID);
    assert_eq!(console.console_type(), "XboxSeriesX");
    assert_eq!(console.power_state(), "ConnectedStandby");
    assert_eq!(session.path(), SESSION_PATH);
}

#[test]
fn no_fixture_holds_a_live_token() {
    assert_no_token_in_fixtures(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"));
}
