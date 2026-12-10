//! The device code flow against a local server. Every value is made up.

use std::{
    future::{Ready, ready},
    sync::Mutex,
    time::{Duration, SystemTime},
};

use serde_json::{Value, json};
use seriousx_auth::{AuthClient, AuthError, AuthState, ClientId, Endpoints, Service};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_string_contains, method, path},
};

const CLIENT_ID: &str = "0000-test-client";
const DEVICE_CODE: &str = "fake-device-code";
const ACCESS_TOKEN: &str = "fake-access-token";
const REFRESH_TOKEN: &str = "fake-refresh-token";
const BODY_MARKER: &str = "fake-secret-in-body";

const DEVICE_CODE_PATH: &str = "/consumers/oauth2/v2.0/devicecode";
const TOKEN_PATH: &str = "/consumers/oauth2/v2.0/token";

fn client(server: &MockServer) -> AuthClient {
    let endpoints = Endpoints::production()
        .with_base_url(Service::MicrosoftLogin, &server.uri())
        .unwrap();
    AuthClient::new(ClientId::new(CLIENT_ID).unwrap(), endpoints).unwrap()
}

fn device_code_body(expires_in: u64, interval: u64) -> Value {
    json!({
        "device_code": DEVICE_CODE,
        "user_code": "ABCD1234",
        "verification_uri": "https://login.example.test/device",
        "expires_in": expires_in,
        "interval": interval,
        "message": "ignored"
    })
}

async fn mount_device_code(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(DEVICE_CODE_PATH))
        .respond_with(response)
        .mount(server)
        .await;
}

fn oauth_error(code: &str) -> ResponseTemplate {
    ResponseTemplate::new(400).set_body_json(json!({ "error": code }))
}

fn token_success() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "token_type": "Bearer",
        "scope": "ignored",
        "expires_in": 3600,
        "access_token": ACCESS_TOKEN,
        "refresh_token": REFRESH_TOKEN
    }))
}

/// Records each wait and returns at once, so that no test waits.
#[derive(Default)]
struct Waits(Mutex<Vec<Duration>>);

impl Waits {
    fn sleep(&self) -> impl Fn(Duration) -> Ready<()> + '_ {
        |duration| {
            self.0.lock().unwrap().push(duration);
            ready(())
        }
    }

    fn seconds(&self) -> Vec<u64> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .map(Duration::as_secs)
            .collect()
    }
}

#[tokio::test]
async fn requests_a_code_with_the_client_id_and_scope() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(DEVICE_CODE_PATH))
        .and(body_string_contains(format!("client_id={CLIENT_ID}")))
        .and(body_string_contains(
            "scope=xboxlive.signin+openid+profile+offline_access",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(device_code_body(900, 5)))
        .expect(1)
        .mount(&server)
        .await;

    let code = client(&server).request_device_code().await.unwrap();

    assert_eq!(code.user_code(), "ABCD1234");
    assert_eq!(code.verification_uri(), "https://login.example.test/device");
    assert_eq!(code.expires_in(), Duration::from_secs(900));
    let now = SystemTime::UNIX_EPOCH;
    assert_eq!(
        code.awaiting_user(now),
        AuthState::AwaitingUser {
            url: "https://login.example.test/device".to_owned(),
            code: "ABCD1234".to_owned(),
            expires_at: now + Duration::from_secs(900),
        }
    );
}

#[tokio::test]
async fn polls_until_the_user_signs_in() {
    let server = MockServer::start().await;
    mount_device_code(
        &server,
        ResponseTemplate::new(200).set_body_json(device_code_body(900, 5)),
    )
    .await;
    Mock::given(method("POST"))
        .and(path(TOKEN_PATH))
        .respond_with(oauth_error("authorization_pending"))
        .up_to_n_times(2)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(TOKEN_PATH))
        .and(body_string_contains(format!("device_code={DEVICE_CODE}")))
        .and(body_string_contains(format!("client_id={CLIENT_ID}")))
        .and(body_string_contains(
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code",
        ))
        .respond_with(token_success())
        .mount(&server)
        .await;
    let client = client(&server);
    let waits = Waits::default();

    let code = client.request_device_code().await.unwrap();
    let tokens = client.poll_device_code(&code, waits.sleep()).await.unwrap();

    assert_eq!(tokens.access_token.expose(), ACCESS_TOKEN);
    assert_eq!(tokens.refresh_token.expose(), REFRESH_TOKEN);
    assert_eq!(tokens.expires_in, Duration::from_secs(3600));
    assert_eq!(waits.seconds(), [5, 5, 5]);
}

#[tokio::test]
async fn slow_down_lengthens_the_next_wait() {
    let server = MockServer::start().await;
    mount_device_code(
        &server,
        ResponseTemplate::new(200).set_body_json(device_code_body(900, 5)),
    )
    .await;
    Mock::given(method("POST"))
        .and(path(TOKEN_PATH))
        .respond_with(oauth_error("slow_down"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(TOKEN_PATH))
        .respond_with(token_success())
        .mount(&server)
        .await;
    let client = client(&server);
    let waits = Waits::default();

    let code = client.request_device_code().await.unwrap();
    client.poll_device_code(&code, waits.sleep()).await.unwrap();

    assert_eq!(waits.seconds(), [5, 10]);
}

#[tokio::test]
async fn an_error_code_from_the_server_ends_the_poll() {
    for (error_code, matches_expected) in [
        (
            "authorization_declined",
            (|error| matches!(error, AuthError::SignInDeclined)) as fn(&AuthError) -> bool,
        ),
        ("expired_token", |error| {
            matches!(error, AuthError::SignInExpired)
        }),
        (
            "bad_verification_code",
            |error| matches!(error, AuthError::SignInRejected { code } if code == "bad_verification_code"),
        ),
        (
            "Not A Plain Code!",
            |error| matches!(error, AuthError::SignInRejected { code } if code == "unrecognised"),
        ),
    ] {
        let server = MockServer::start().await;
        mount_device_code(
            &server,
            ResponseTemplate::new(200).set_body_json(device_code_body(900, 5)),
        )
        .await;
        Mock::given(method("POST"))
            .and(path(TOKEN_PATH))
            .respond_with(oauth_error(error_code))
            .expect(1)
            .mount(&server)
            .await;
        let client = client(&server);
        let waits = Waits::default();

        let code = client.request_device_code().await.unwrap();
        let error = client
            .poll_device_code(&code, waits.sleep())
            .await
            .unwrap_err();

        assert!(matches_expected(&error), "{error_code} gave {error:?}");
    }
}

#[tokio::test]
async fn the_poll_stops_when_the_code_lifetime_has_passed() {
    let server = MockServer::start().await;
    mount_device_code(
        &server,
        ResponseTemplate::new(200).set_body_json(device_code_body(10, 5)),
    )
    .await;
    Mock::given(method("POST"))
        .and(path(TOKEN_PATH))
        .respond_with(oauth_error("authorization_pending"))
        .expect(2)
        .mount(&server)
        .await;
    let client = client(&server);
    let waits = Waits::default();

    let code = client.request_device_code().await.unwrap();
    let error = client
        .poll_device_code(&code, waits.sleep())
        .await
        .unwrap_err();

    assert!(matches!(error, AuthError::SignInExpired), "{error:?}");
    assert_eq!(waits.seconds(), [5, 5]);
}

#[tokio::test]
async fn an_error_never_contains_the_response_body() {
    for response in [
        ResponseTemplate::new(500).set_body_string(BODY_MARKER),
        ResponseTemplate::new(200).set_body_string(BODY_MARKER),
        ResponseTemplate::new(200).set_body_json(json!({ "device_code": 1, "note": BODY_MARKER })),
    ] {
        let server = MockServer::start().await;
        mount_device_code(&server, response).await;

        let error = client(&server).request_device_code().await.unwrap_err();

        let text = format!("{error} {error:?}");
        assert!(!text.contains(BODY_MARKER), "body leaked into: {text}");
        assert!(matches!(
            error,
            AuthError::UnexpectedStatus { status: 500, .. } | AuthError::InvalidResponse { .. }
        ));
    }
}

#[tokio::test]
async fn unsafe_values_in_the_code_response_are_rejected() {
    let mut control_character = device_code_body(900, 5);
    control_character["user_code"] = json!("AB\u{1b}[31mCD");
    let mut plain_http = device_code_body(900, 5);
    plain_http["verification_uri"] = json!("http://login.example.test/device");
    let no_lifetime = device_code_body(0, 5);

    for (body, field) in [
        (control_character, "user_code"),
        (plain_http, "verification_uri"),
        (no_lifetime, "expires_in"),
    ] {
        let server = MockServer::start().await;
        mount_device_code(&server, ResponseTemplate::new(200).set_body_json(body)).await;

        let error = client(&server).request_device_code().await.unwrap_err();

        assert!(
            matches!(error, AuthError::InvalidField { field: reported, .. } if reported == field),
            "{field} gave {error:?}"
        );
    }
}
