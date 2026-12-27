//! The console list request against a local server. Every value is made up.

mod support;

use serde_json::{Value, json};
use seriousx_auth::AuthError;
use seriousx_signalling::{SignallingError, StreamResolution};
use support::{
    BEARER, CONSOLES_PATH, auth::ok, console_body as console, console_list_body as list,
    mount_unauthorized, signed_in_client,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path},
};

async fn mount_list(server: &MockServer, response: ResponseTemplate, times: u64) {
    Mock::given(method("GET"))
        .and(path(CONSOLES_PATH))
        .and(header("authorization", BEARER))
        .respond_with(response)
        .expect(times)
        .mount(server)
        .await;
}

#[tokio::test]
async fn the_consoles_are_returned_with_their_fields() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let consoles = [
        console("Living room", "F000000000000001"),
        console("Salle \u{e0} manger", "F000000000000002"),
    ];
    mount_list(&server, ok(list(&consoles, Value::Null)), 1).await;

    let list = client.consoles().await.unwrap();

    assert!(!list.more_available);
    assert_eq!(list.consoles.len(), 2);
    let first = &list.consoles[0];
    assert_eq!(first.name(), "Living room");
    assert_eq!(first.server_id(), "F000000000000001");
    assert_eq!(first.console_type(), "XboxSeriesX");
    assert_eq!(first.power_state(), "ConnectedStandby");
    assert_eq!(list.consoles[1].name(), "Salle \u{e0} manger");
}

#[tokio::test]
async fn the_request_carries_the_headers_of_the_reference() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    mount_list(&server, ok(list(&[], Value::Null)), 1).await;

    client.consoles().await.unwrap();

    let requests = server.received_requests().await.unwrap();
    let request = requests
        .iter()
        .find(|request| request.url.path() == CONSOLES_PATH)
        .unwrap();
    let value = |name: &str| request.headers.get(name).unwrap().to_str().unwrap();
    assert_eq!(value("accept"), "application/json");
    assert_eq!(value("x-gssv-client"), "XboxComBrowser");
    assert_eq!(request.headers.get_all("content-type").iter().count(), 1);
    assert_eq!(value("content-type"), "application/json");
    let device_info: Value = serde_json::from_str(value("x-ms-device-info")).unwrap();
    assert_eq!(device_info["dev"]["os"]["name"], "windows");
}

#[tokio::test]
async fn a_reduced_client_reports_android() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let client = client.with_resolution(StreamResolution::Reduced);
    mount_list(&server, ok(list(&[], Value::Null)), 1).await;

    client.consoles().await.unwrap();

    let requests = server.received_requests().await.unwrap();
    let request = requests
        .iter()
        .find(|request| request.url.path() == CONSOLES_PATH)
        .unwrap();
    let device_info: Value = serde_json::from_str(
        request
            .headers
            .get("x-ms-device-info")
            .unwrap()
            .to_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(device_info["dev"]["os"]["name"], "android");
}

#[tokio::test]
async fn a_new_resolution_goes_with_the_next_request() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let client = client.with_resolution(StreamResolution::Reduced);
    mount_list(&server, ok(list(&[], Value::Null)), 2).await;

    client.consoles().await.unwrap();
    client.set_resolution(StreamResolution::Full);
    client.consoles().await.unwrap();

    let requests = server.received_requests().await.unwrap();
    let systems: Vec<Value> = requests
        .iter()
        .filter(|request| request.url.path() == CONSOLES_PATH)
        .map(|request| {
            let value = request.headers.get("x-ms-device-info").unwrap();
            let info: Value = serde_json::from_str(value.to_str().unwrap()).unwrap();
            info["dev"]["os"]["name"].clone()
        })
        .collect();
    assert_eq!(systems, ["android", "windows"]);
}

#[tokio::test]
async fn an_account_without_a_console_gives_an_empty_list() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    mount_list(&server, ok(list(&[], Value::Null)), 1).await;

    let list = client.consoles().await.unwrap();

    assert!(list.consoles.is_empty());
    assert!(!list.more_available);
}

#[tokio::test]
async fn a_continuation_token_marks_the_list_as_incomplete() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    let consoles = [console("Living room", "F000000000000001")];
    mount_list(&server, ok(list(&consoles, json!("next-page"))), 1).await;

    let list = client.consoles().await.unwrap();

    assert_eq!(list.consoles.len(), 1);
    assert!(list.more_available);
}

#[tokio::test]
async fn a_list_without_a_continuation_token_field_is_complete() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    mount_list(&server, ok(json!({ "results": [] })), 1).await;

    let list = client.consoles().await.unwrap();

    assert!(!list.more_available);
}

#[tokio::test]
async fn a_value_that_is_not_accepted_is_rejected_by_its_field_name() {
    let over_long = "F".repeat(65);
    let mut no_type = console("Living room", "F000000000000001");
    no_type["consoleType"] = json!("");
    let mut spaced_state = console("Living room", "F000000000000001");
    spaced_state["powerState"] = json!("Connected Standby");
    let cases = [
        (
            console("red\u{1b}[31m", "F000000000000001"),
            "results.deviceName",
        ),
        (console("Living room", &over_long), "results.serverId"),
        (no_type, "results.consoleType"),
        (spaced_state, "results.powerState"),
    ];

    for (console, expected) in cases {
        let server = MockServer::start().await;
        let (client, _) = signed_in_client(&server, 1).await;
        mount_list(&server, ok(list(&[console], Value::Null)), 1).await;

        let error = client.consoles().await.unwrap_err();

        assert!(
            matches!(error, SignallingError::InvalidField { field } if field == expected),
            "{expected}: {error:?}"
        );
    }
}

#[tokio::test]
async fn a_response_that_is_not_the_expected_json_is_an_error() {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    mount_list(&server, ok(json!({ "totalItems": 0 })), 1).await;

    let error = client.consoles().await.unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::InvalidResponse { .. })
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn after_one_http_401_the_tokens_are_refreshed_and_the_request_is_sent_again() {
    let server = MockServer::start().await;
    let (client, store) = signed_in_client(&server, 2).await;
    mount_unauthorized(&server, "GET", CONSOLES_PATH, 1).await;
    let consoles = [console("Living room", "F000000000000001")];
    mount_list(&server, ok(list(&consoles, Value::Null)), 1).await;

    let list = client.consoles().await.unwrap();

    assert_eq!(list.consoles.len(), 1);
    assert!(store.stored().is_some());
}

#[tokio::test]
async fn after_two_http_401_the_sign_in_is_forgotten() {
    let server = MockServer::start().await;
    let (client, store) = signed_in_client(&server, 2).await;
    mount_unauthorized(&server, "GET", CONSOLES_PATH, 2).await;

    let error = client.consoles().await.unwrap_err();

    assert!(
        matches!(error, SignallingError::Auth(AuthError::Unauthorized)),
        "{error:?}"
    );
    assert_eq!(store.stored(), None);
}

#[tokio::test]
async fn another_status_is_reported_without_a_retry() {
    let server = MockServer::start().await;
    let (client, store) = signed_in_client(&server, 1).await;
    mount_list(&server, ResponseTemplate::new(503), 1).await;

    let error = client.consoles().await.unwrap_err();

    assert!(
        matches!(
            error,
            SignallingError::Auth(AuthError::UnexpectedStatus { status: 503, .. })
        ),
        "{error:?}"
    );
    assert!(store.stored().is_some());
}
