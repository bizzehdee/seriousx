//! The console listing against a local server. Every value is made up.

mod support;

use serde_json::{Value, json};
use seriousx_app::consoles::{ConsolesError, list_consoles};
use support::{
    CONSOLES_PATH, assert_no_token, auth::ok, console_body, console_list_body, signed_in_client,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

/// Lists the consoles of a server that answers the list request with
/// `response`, and returns the result and the output.
async fn listed(response: ResponseTemplate) -> (Result<(), ConsolesError>, String) {
    let server = MockServer::start().await;
    let (client, _) = signed_in_client(&server, 1).await;
    Mock::given(method("GET"))
        .and(path(CONSOLES_PATH))
        .respond_with(response)
        .expect(1)
        .mount(&server)
        .await;
    let mut out = Vec::new();

    let result = list_consoles(&client, &mut out).await;

    (result, String::from_utf8(out).unwrap())
}

#[tokio::test]
async fn each_console_is_printed_with_its_four_fields() {
    let consoles = [
        console_body("Living room", "F000000000000001"),
        console_body("Salle \u{e0} manger", "F000000000000002"),
    ];

    let (result, out) = listed(ok(console_list_body(&consoles, Value::Null))).await;

    result.unwrap();
    assert_eq!(
        out,
        "Consoles on the account: 2\n\
         \n\
         Living room\n\
         \x20 Server ID    F000000000000001\n\
         \x20 Type         XboxSeriesX\n\
         \x20 Power state  ConnectedStandby\n\
         \n\
         Salle \u{e0} manger\n\
         \x20 Server ID    F000000000000002\n\
         \x20 Type         XboxSeriesX\n\
         \x20 Power state  ConnectedStandby\n"
    );
    assert_no_token(&out);
}

#[tokio::test]
async fn an_account_without_a_console_is_reported_in_one_line() {
    let (result, out) = listed(ok(console_list_body(&[], Value::Null))).await;

    result.unwrap();
    assert_eq!(
        out,
        "The streaming service lists no console for the account.\n"
    );
}

#[tokio::test]
async fn an_incomplete_list_is_marked() {
    let consoles = [console_body("Living room", "F000000000000001")];

    let (result, out) = listed(ok(console_list_body(&consoles, json!("next-page")))).await;

    result.unwrap();
    assert!(out.starts_with("Consoles on the account: 1\n"), "{out}");
    assert!(
        out.ends_with("\nThe service has more consoles than it sent. Only these are shown.\n"),
        "{out}"
    );
}

#[tokio::test]
async fn a_failed_request_is_an_error_and_prints_nothing() {
    let (result, out) = listed(ResponseTemplate::new(503)).await;

    let error = result.unwrap_err();
    assert!(matches!(error, ConsolesError::Signalling(_)), "{error:?}");
    assert_eq!(error.to_string(), "the console list could not be requested");
    assert_eq!(out, "");
}
