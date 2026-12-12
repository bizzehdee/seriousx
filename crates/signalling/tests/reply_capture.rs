//! The capture of the raw replies of the streaming service. Every value is
//! made up.

mod support;

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use serde_json::{Value, json};
use seriousx_core::IceCandidate;
use seriousx_signalling::SignallingClient;
use support::{
    CONNECT_PATH, ICE_PATH, SDP_PATH, TestTime,
    auth::{MSAL_PATH, MSAL_TOKEN, REFRESH_ONE, mount, ok},
    mount_states, session, signed_in_client, state,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

const TIMEOUT: Duration = Duration::from_secs(30);
const OFFER: &str = "v=0\r\ns=offer\r\n";
const SDP_BODY: &str = r#"{"exchangeResponse":"{\"sdp\":\"v=0\\r\\ns=answer\\r\\n\",\"sdpType\":\"answer\"}","other":1}"#;
const ICE_BODY: &str = r#"{"exchangeResponse":"[{\"candidate\":\"a=candidate:1 1 UDP 100 198.51.100.20 9002 typ host \",\"sdpMid\":\"0\",\"sdpMLineIndex\":\"0\"}]"}"#;

type Captured = Arc<Mutex<Vec<(&'static str, Vec<u8>)>>>;

/// `client` with a capture that keeps each reply in the list it returns.
fn capturing(client: SignallingClient) -> (SignallingClient, Captured) {
    let captured = Captured::default();
    let sink = Arc::clone(&captured);
    let client = client
        .with_reply_capture(move |name, body| sink.lock().unwrap().push((name, body.to_vec())));
    (client, captured)
}

fn body(text: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(text, "application/json")
}

/// Mounts the request that sends something at `at`, and the replies to the
/// requests for the console's part, in their order.
async fn mount_exchange(server: &MockServer, at: &str, replies: Vec<ResponseTemplate>) {
    Mock::given(method("POST"))
        .and(path(at))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(server)
        .await;
    for reply in replies {
        Mock::given(method("GET"))
            .and(path(at))
            .respond_with(reply)
            .up_to_n_times(1)
            .expect(1)
            .mount(server)
            .await;
    }
}

fn candidate() -> IceCandidate {
    IceCandidate {
        candidate: "candidate:1 1 udp 2113937151 192.0.2.10 50000 typ host".to_owned(),
        sdp_mid: Some("0".to_owned()),
        sdp_m_line_index: Some(0),
        username_fragment: None,
    }
}

#[tokio::test]
async fn the_capture_receives_each_reply_of_the_console_as_it_was_sent() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    // Captured from here on: the replies before it are another test's.
    let session = session(&server, &client).await;
    let (client, captured) = capturing(client);
    let not_yet = || ResponseTemplate::new(204);
    mount_exchange(&server, SDP_PATH, vec![not_yet(), body(SDP_BODY)]).await;
    mount_exchange(&server, ICE_PATH, vec![not_yet(), body(ICE_BODY)]).await;
    let time = TestTime::new();

    let answer = client
        .exchange_sdp(&session, OFFER, TIMEOUT, |d| time.sleep(d), || time.now())
        .await
        .unwrap();
    let candidates = client
        .exchange_ice(
            &session,
            &[candidate()],
            TIMEOUT,
            |d| time.sleep(d),
            || time.now(),
        )
        .await
        .unwrap();

    assert_eq!(answer, "v=0\r\ns=answer\r\n");
    assert_eq!(candidates.len(), 1);
    // A "not yet" reply has no body and is not captured.
    assert_eq!(
        *captured.lock().unwrap(),
        [
            ("sdp-answer", SDP_BODY.as_bytes().to_vec()),
            ("ice-candidates", ICE_BODY.as_bytes().to_vec()),
        ]
    );
}

#[tokio::test]
async fn a_reply_that_the_client_refuses_is_captured_as_well() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    // Captured from here on: the replies before it are another test's.
    let session = session(&server, &client).await;
    let (client, captured) = capturing(client);
    mount_exchange(&server, SDP_PATH, vec![body(r#"{"unexpected":true}"#)]).await;
    let time = TestTime::new();

    let result = client
        .exchange_sdp(&session, OFFER, TIMEOUT, |d| time.sleep(d), || time.now())
        .await;

    assert!(result.is_err());
    assert_eq!(
        *captured.lock().unwrap(),
        [("sdp-answer", br#"{"unexpected":true}"#.to_vec())]
    );
}

#[tokio::test]
async fn the_capture_receives_each_reply_before_the_connection_in_order() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let (client, captured) = capturing(client);
    let states = [
        state("Provisioning"),
        state("ReadyToConnect"),
        state("Provisioned"),
    ];
    mount_states(&server, &states).await;
    mount(
        &server,
        MSAL_PATH,
        &format!("refresh_token={REFRESH_ONE}"),
        ok(json!({ "access_token": MSAL_TOKEN })),
        1,
    )
    .await;
    Mock::given(method("POST"))
        .and(path(CONNECT_PATH))
        .respond_with(ResponseTemplate::new(202))
        .expect(1)
        .mount(&server)
        .await;
    let time = TestTime::new();

    let session = session(&server, &client).await;
    client
        .wait_until_ready(&session, TIMEOUT, |d| time.sleep(d), || time.now())
        .await
        .unwrap();

    let captured = captured.lock().unwrap();
    let names: Vec<_> = captured.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "console-list",
            "session-start",
            "session-state",
            "session-state",
            "msal-delivery",
            "session-state",
        ]
    );
    let json_of = |index: usize| serde_json::from_slice::<Value>(&captured[index].1).unwrap();
    assert_eq!(json_of(0)["results"][0]["deviceName"], json!("Living room"));
    assert_eq!(json_of(1)["state"], json!("Provisioning"));
    assert_eq!([json_of(2), json_of(3), json_of(5)], states);
    // The service answers the delivery with no body.
    assert!(captured[4].1.is_empty());
}
