//! The sign-in sequence against a local server. Every value is made up.

use std::{
    future::ready,
    time::{Duration, SystemTime},
};

use serde_json::{Value, json};
use seriousx_app::sign_in::{SignInError, sign_in};
use seriousx_auth::{AuthClient, AuthError, ClientId, Endpoints, Service};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_string_contains, method, path},
};

const DEVICE_CODE: &str = "fake-device-code";
const ACCESS_TOKEN: &str = "fake-access-token";
const REFRESH_TOKEN: &str = "fake-refresh-token";
const USER_TOKEN: &str = "fake-user-token";
const WEB_TOKEN: &str = "fake-web-token";
const GSSV_TOKEN: &str = "fake-gssv-token";
const STREAMING_TOKEN: &str = "fake-streaming-token";
const USER_HASH: &str = "0000000000000000001";
const HIDDEN: [&str; 8] = [
    DEVICE_CODE,
    ACCESS_TOKEN,
    REFRESH_TOKEN,
    USER_TOKEN,
    WEB_TOKEN,
    GSSV_TOKEN,
    STREAMING_TOKEN,
    USER_HASH,
];

/// 2026-12-10 12:34:56 UTC.
const NOW_UNIX_SECS: u64 = 1_796_906_096;

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(NOW_UNIX_SECS)
}

fn client(server: &MockServer) -> AuthClient {
    let mut endpoints = Endpoints::production();
    for service in [
        Service::MicrosoftLogin,
        Service::XboxUserAuth,
        Service::XboxXsts,
        Service::XhomeStreaming,
    ] {
        endpoints = endpoints.with_base_url(service, &server.uri()).unwrap();
    }
    AuthClient::new(ClientId::new("0000-test-client").unwrap(), endpoints).unwrap()
}

fn xbox_token(token: &str, not_after: &str) -> Value {
    json!({
        "IssueInstant": "2026-12-10T12:34:56.0000000Z",
        "NotAfter": not_after,
        "Token": token,
        "DisplayClaims": { "xui": [{ "uhs": USER_HASH }] }
    })
}

async fn mount(server: &MockServer, request_path: &str, body_part: &str, response: Value) {
    Mock::given(method("POST"))
        .and(path(request_path))
        .and(body_string_contains(body_part))
        .respond_with(ResponseTemplate::new(200).set_body_json(response))
        .mount(server)
        .await;
}

async fn mount_device_code(server: &MockServer) {
    mount(
        server,
        "/consumers/oauth2/v2.0/devicecode",
        "client_id",
        json!({
            "device_code": DEVICE_CODE,
            "user_code": "ABCD1234",
            "verification_uri": "https://login.example.test/device",
            "expires_in": 900,
            "interval": 5
        }),
    )
    .await;
}

async fn run(server: &MockServer) -> (Result<(), SignInError>, String) {
    let mut output = Vec::new();
    let result = sign_in(&client(server), |_| ready(()), now, &mut output).await;
    (result, String::from_utf8(output).unwrap())
}

#[tokio::test]
async fn a_complete_sign_in_prints_the_code_and_five_expiry_times() {
    let server = MockServer::start().await;
    mount_device_code(&server).await;
    mount(
        &server,
        "/consumers/oauth2/v2.0/token",
        DEVICE_CODE,
        json!({
            "token_type": "Bearer",
            "expires_in": 3600,
            "access_token": ACCESS_TOKEN,
            "refresh_token": REFRESH_TOKEN
        }),
    )
    .await;
    mount(
        &server,
        "/user/authenticate",
        ACCESS_TOKEN,
        xbox_token(USER_TOKEN, "2026-12-24T12:34:56.0000000Z"),
    )
    .await;
    mount(
        &server,
        "/xsts/authorize",
        "http://xboxlive.com",
        xbox_token(WEB_TOKEN, "2026-12-11T04:34:56.0000000Z"),
    )
    .await;
    mount(
        &server,
        "/xsts/authorize",
        "http://gssv.xboxlive.com/",
        xbox_token(GSSV_TOKEN, "2026-12-11T05:34:56.0000000Z"),
    )
    .await;
    mount(
        &server,
        "/v2/login/user",
        GSSV_TOKEN,
        json!({
            "gsToken": STREAMING_TOKEN,
            "durationInSeconds": 14400,
            "offeringSettings": { "regions": [
                { "name": "RegionOne", "baseUri": "https://one.example.test", "isDefault": false },
                { "name": "RegionTwo", "baseUri": "https://two.example.test", "isDefault": true }
            ] }
        }),
    )
    .await;

    let (result, output) = run(&server).await;

    result.unwrap();
    assert_eq!(
        output,
        "To sign in, open https://login.example.test/device in a browser on any device and enter the code ABCD1234\n\
         The code works until 2026-12-10 12:49:56 UTC. Waiting for the sign-in.\n\
         \n\
         Signed in. Each token expires at:\n\
         \x20 Microsoft access token  2026-12-10 13:34:56 UTC\n\
         \x20 Xbox user token         2026-12-24 12:34:56 UTC\n\
         \x20 Web token               2026-12-11 04:34:56 UTC\n\
         \x20 Streaming XSTS token    2026-12-11 05:34:56 UTC\n\
         \x20 Streaming token         2026-12-10 16:34:56 UTC\n\
         Streaming regions: 2. Default region: RegionTwo.\n\
         No token was stored. The next start must sign in again.\n"
    );
    for hidden in HIDDEN {
        assert!(!output.contains(hidden), "{hidden} leaked into: {output}");
    }
}

#[tokio::test]
async fn a_declined_sign_in_stops_after_the_code_was_printed() {
    let server = MockServer::start().await;
    mount_device_code(&server).await;
    Mock::given(method("POST"))
        .and(path("/consumers/oauth2/v2.0/token"))
        .respond_with(
            ResponseTemplate::new(400).set_body_json(json!({ "error": "authorization_declined" })),
        )
        .mount(&server)
        .await;

    let (result, output) = run(&server).await;

    assert!(
        matches!(result, Err(SignInError::Auth(AuthError::SignInDeclined))),
        "{result:?}"
    );
    assert!(output.contains("enter the code ABCD1234"), "{output}");
    assert!(!output.contains("expires at"), "{output}");
}
