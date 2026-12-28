//! The streaming token exchange against a local server. Every value is made up.

use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use seriousx_auth::{
    AuthClient, AuthError, ClientId, Endpoints, Offering, Secret, Service, XboxToken,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path},
};

const GSSV_TOKEN: &str = "fake-gssv-token";
const STREAMING_TOKEN: &str = "fake-streaming-token";
const LOGIN_PATH: &str = "/v2/login/user";

fn client(server: &MockServer) -> AuthClient {
    let endpoints = Endpoints::production()
        .with_base_url(Service::XhomeStreaming, &server.uri())
        .unwrap();
    AuthClient::new(ClientId::new("0000-test-client").unwrap(), endpoints).unwrap()
}

fn gssv_token() -> XboxToken {
    XboxToken {
        token: Secret::new(GSSV_TOKEN.to_owned()).unwrap(),
        user_hash: "0000000000000000001".to_owned(),
        xuid: None,
        gamertag: None,
        not_after: SystemTime::UNIX_EPOCH,
    }
}

fn region(name: &str, base_uri: &str, is_default: bool) -> Value {
    json!({
        "name": name,
        "baseUri": base_uri,
        "networkTestHostname": "ignored.example.test",
        "isDefault": is_default,
        "systemUpdateGroups": null,
        "fallbackPriority": -1
    })
}

fn token_body(regions: Value) -> Value {
    json!({
        "offeringSettings": {
            "allowRegionSelection": false,
            "regions": regions,
            "selectableServerTypes": null,
            "clientCloudSettings": { "Environments": [] }
        },
        "market": "GB",
        "gsToken": STREAMING_TOKEN,
        "tokenType": "bearer",
        "durationInSeconds": 14400
    })
}

fn two_regions(first_is_default: bool, second_is_default: bool) -> Value {
    json!([
        region("RegionOne", "https://one.example.test", first_is_default),
        region("RegionTwo", "https://two.example.test", second_is_default),
    ])
}

async fn mount(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(LOGIN_PATH))
        .respond_with(response)
        .mount(server)
        .await;
}

#[tokio::test]
async fn exchanges_the_gssv_token_for_a_streaming_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(LOGIN_PATH))
        .and(header("x-gssv-client", "XboxComBrowser"))
        .and(body_json(
            json!({ "token": GSSV_TOKEN, "offeringId": "xhome" }),
        ))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(token_body(two_regions(false, true))),
        )
        .expect(1)
        .mount(&server)
        .await;

    let token = client(&server)
        .request_streaming_token(&gssv_token(), Offering::Home)
        .await
        .unwrap();

    assert_eq!(token.token.expose(), STREAMING_TOKEN);
    assert_eq!(token.expires_in, Duration::from_secs(14400));
    let names: Vec<_> = token
        .regions
        .iter()
        .map(|region| region.name.as_str())
        .collect();
    assert_eq!(names, ["RegionOne", "RegionTwo"]);
    let default = token.default_region().unwrap();
    assert_eq!(default.name, "RegionTwo");
    assert_eq!(default.base_uri.as_str(), "https://two.example.test/");
}

#[tokio::test]
async fn no_default_flag_gives_no_default_region() {
    let server = MockServer::start().await;
    mount(
        &server,
        ResponseTemplate::new(200).set_body_json(token_body(two_regions(false, false))),
    )
    .await;

    let token = client(&server)
        .request_streaming_token(&gssv_token(), Offering::Home)
        .await
        .unwrap();

    assert_eq!(token.default_region(), None);
}

#[tokio::test]
async fn unsafe_values_in_the_response_are_rejected() {
    let mut no_lifetime = token_body(two_regions(true, false));
    no_lifetime["durationInSeconds"] = json!(0);
    let no_regions = token_body(json!([]));
    let control_character = token_body(json!([region(
        "Region\u{1b}[31m",
        "https://one.example.test",
        true
    )]));
    let plain_http = token_body(json!([region(
        "RegionOne",
        "http://one.example.test",
        true
    )]));

    for (body, field) in [
        (no_lifetime, "durationInSeconds"),
        (no_regions, "offeringSettings.regions"),
        (control_character, "offeringSettings.regions.name"),
        (plain_http, "offeringSettings.regions.baseUri"),
    ] {
        let server = MockServer::start().await;
        mount(&server, ResponseTemplate::new(200).set_body_json(body)).await;

        let error = client(&server)
            .request_streaming_token(&gssv_token(), Offering::Home)
            .await
            .unwrap_err();

        assert!(
            matches!(error, AuthError::InvalidField { field: reported, .. } if reported == field),
            "{field} gave {error:?}"
        );
    }
}

#[tokio::test]
async fn a_forbidden_answer_is_reported_with_its_status_and_service() {
    let server = MockServer::start().await;
    mount(&server, ResponseTemplate::new(403)).await;

    let error = client(&server)
        .request_streaming_token(&gssv_token(), Offering::Home)
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            AuthError::UnexpectedStatus {
                service: Service::XhomeStreaming,
                status: 403
            }
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn no_token_appears_in_debug_or_error_text() {
    let server = MockServer::start().await;
    mount(
        &server,
        ResponseTemplate::new(200).set_body_json(token_body(two_regions(true, false))),
    )
    .await;
    let token = client(&server)
        .request_streaming_token(&gssv_token(), Offering::Home)
        .await
        .unwrap();

    let server = MockServer::start().await;
    let mut wrong_type = token_body(two_regions(true, false));
    wrong_type["durationInSeconds"] = json!("soon");
    mount(
        &server,
        ResponseTemplate::new(200).set_body_json(wrong_type),
    )
    .await;
    let error = client(&server)
        .request_streaming_token(&gssv_token(), Offering::Home)
        .await
        .unwrap_err();

    let text = format!("{token:?} {error} {error:?}");
    for hidden in [GSSV_TOKEN, STREAMING_TOKEN] {
        assert!(!text.contains(hidden), "{hidden} leaked into: {text}");
    }
}
