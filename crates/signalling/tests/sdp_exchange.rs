//! The SDP exchange against a local server. Every value is made up.

mod support;

use std::time::Duration;

use serde_json::{Value, json};
use seriousx_auth::{AuthError, Service};
use seriousx_signalling::{Session, SignallingClient, SignallingError};
use support::{BEARER, SDP_PATH, TestTime, mount_unauthorized, session, signed_in_client};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path},
};

const TIMEOUT: Duration = Duration::from_secs(10);
const OFFER: &str = "v=0\r\no=- 1 1 IN IP4 127.0.0.1\r\ns=offer\r\n";
const ANSWER: &str = "v=0\r\no=- 2 2 IN IP4 127.0.0.1\r\ns=answer\r\n";

async fn exchange(
    client: &SignallingClient,
    session: &Session,
    time: &TestTime,
    timeout: Duration,
) -> Result<String, SignallingError> {
    client
        .exchange_sdp(
            session,
            OFFER,
            timeout,
            |duration| time.sleep(duration),
            || time.now(),
        )
        .await
}

/// Mounts the offer request with the body of the reference, and requires
/// `times` requests.
async fn mount_offer(server: &MockServer, response: ResponseTemplate, times: u64) {
    let body = json!({
        "messageType": "offer",
        "sdp": OFFER,
        "requestId": "1",
        "configuration": {
            "chatConfiguration": {
                "bytesPerSample": 2,
                "expectedClipDurationMs": 20,
                "format": { "codec": "opus", "container": "webm" },
                "numChannels": 1,
                "sampleFrequencyHz": 24000,
            },
            "chat": { "minVersion": 1, "maxVersion": 1 },
            "control": { "minVersion": 1, "maxVersion": 3 },
            "input": { "minVersion": 1, "maxVersion": 9 },
            "message": { "minVersion": 1, "maxVersion": 1 },
            "reliableinput": { "minVersion": 9, "maxVersion": 9 },
            "unreliableinput": { "minVersion": 9, "maxVersion": 9 },
        },
    });
    Mock::given(method("POST"))
        .and(path(SDP_PATH))
        .and(header("authorization", BEARER))
        .and(body_json(body))
        .respond_with(response)
        .expect(times)
        .mount(server)
        .await;
}

/// Mounts one answer to the request for the SDP answer for each entry of
/// `responses`, given in that order, one time each.
async fn mount_replies(server: &MockServer, responses: Vec<ResponseTemplate>) {
    for response in responses {
        Mock::given(method("GET"))
            .and(path(SDP_PATH))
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

fn answer() -> ResponseTemplate {
    reply(json!({ "sdp": ANSWER, "sdpType": "answer" }))
}

#[tokio::test]
async fn the_offer_is_sent_and_the_answer_is_returned() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_offer(&server, ResponseTemplate::new(202), 1).await;
    mount_replies(&server, vec![not_yet(), not_yet(), answer()]).await;
    let time = TestTime::new();

    let sdp = exchange(&client, &session, &time, TIMEOUT).await.unwrap();

    assert_eq!(sdp, ANSWER);
    assert_eq!(time.slept(), Duration::from_millis(1000));
}

#[tokio::test]
async fn the_wait_ends_at_the_time_limit() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_offer(&server, ResponseTemplate::new(200), 1).await;
    mount_replies(&server, vec![not_yet(), not_yet(), not_yet()]).await;
    let time = TestTime::new();

    let error = exchange(&client, &session, &time, Duration::from_secs(1))
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::ExchangeTimedOut {
                what: "SDP answer",
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "the console sent no SDP answer within 1 seconds"
    );
    assert_eq!(time.slept(), Duration::from_secs(1));
}

#[tokio::test]
async fn a_rejected_offer_ends_the_exchange() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_offer(&server, ResponseTemplate::new(500), 1).await;
    let time = TestTime::new();

    let error = exchange(&client, &session, &time, TIMEOUT)
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::UnexpectedStatus {
                service: Service::XhomeStreaming,
                status: 500
            })
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_failed_request_for_the_answer_ends_the_exchange() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_offer(&server, ResponseTemplate::new(200), 1).await;
    mount_replies(&server, vec![not_yet(), ResponseTemplate::new(503)]).await;
    let time = TestTime::new();

    let error = exchange(&client, &session, &time, TIMEOUT)
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::UnexpectedStatus { status: 503, .. })
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn an_exchange_response_that_is_not_an_answer_is_refused() {
    for (response, field) in [
        (
            ResponseTemplate::new(200).set_body_json(json!({ "exchangeResponse": "not json" })),
            "exchangeResponse",
        ),
        (reply(json!({ "sdpType": "answer" })), "exchangeResponse"),
        (reply(json!({ "sdp": "" })), "sdp"),
        (reply(json!({ "sdp": "v=0\u{1b}[2J" })), "sdp"),
    ] {
        let server = MockServer::start().await;
        let (client, _) = signed_in_client(&server, 1).await;
        let session = session(&server, &client).await;
        mount_offer(&server, ResponseTemplate::new(200), 1).await;
        mount_replies(&server, vec![response]).await;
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

#[tokio::test]
async fn a_reply_without_the_exchange_response_is_refused() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let session = session(&server, &client).await;
    mount_offer(&server, ResponseTemplate::new(200), 1).await;
    mount_replies(
        &server,
        vec![ResponseTemplate::new(200).set_body_json(json!({}))],
    )
    .await;
    let time = TestTime::new();

    let error = exchange(&client, &session, &time, TIMEOUT)
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::InvalidResponse { .. })
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn an_expired_streaming_token_is_refreshed_during_the_wait() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 2).await;
    let session = session(&server, &client).await;
    mount_offer(&server, ResponseTemplate::new(200), 1).await;
    mount_unauthorized(&server, "GET", SDP_PATH, 1).await;
    mount_replies(&server, vec![answer()]).await;
    let time = TestTime::new();

    let sdp = exchange(&client, &session, &time, TIMEOUT).await.unwrap();

    assert_eq!(sdp, ANSWER);
}
