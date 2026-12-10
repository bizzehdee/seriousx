//! The sign-in sequence against a local server. Every value is made up.

use std::{
    future::ready,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use serde_json::{Value, json};
use seriousx_app::sign_in::{SignInError, sign_in};
use seriousx_auth::{
    AuthClient, AuthError, ClientId, CredentialStore, Endpoints, Secret, Service, StoreError,
    TokenManager,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_string_contains, method, path},
};

const DEVICE_CODE: &str = "fake-device-code";
const ACCESS_TOKEN: &str = "fake-access-token";
const REFRESH_TOKEN: &str = "fake-refresh-token";
const STORED_REFRESH_TOKEN: &str = "fake-stored-refresh-token";
const USER_TOKEN: &str = "fake-user-token";
const WEB_TOKEN: &str = "fake-web-token";
const GSSV_TOKEN: &str = "fake-gssv-token";
const STREAMING_TOKEN: &str = "fake-streaming-token";
const USER_HASH: &str = "0000000000000000001";
const HIDDEN: [&str; 9] = [
    DEVICE_CODE,
    ACCESS_TOKEN,
    REFRESH_TOKEN,
    STORED_REFRESH_TOKEN,
    USER_TOKEN,
    WEB_TOKEN,
    GSSV_TOKEN,
    STREAMING_TOKEN,
    USER_HASH,
];

const DEVICE_CODE_PATH: &str = "/consumers/oauth2/v2.0/devicecode";
const TOKEN_PATH: &str = "/consumers/oauth2/v2.0/token";

const EXPIRY_LINES: &str = "Each token expires at:\n\
     \x20 Web token        2026-12-11 04:34:56 UTC\n\
     \x20 Streaming token  2026-12-10 16:34:56 UTC\n\
     Streaming regions: 2. Default region: RegionTwo.\n";

/// 2026-12-10 12:34:56 UTC.
const NOW_UNIX_SECS: u64 = 1_796_906_096;

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(NOW_UNIX_SECS)
}

/// A credential store in memory that the test can read.
#[derive(Clone, Default)]
struct MemoryStore(Arc<Mutex<Option<String>>>);

impl MemoryStore {
    fn holding(value: &str) -> Self {
        Self(Arc::new(Mutex::new(Some(value.to_owned()))))
    }

    fn stored(&self) -> Option<String> {
        self.0.lock().unwrap().clone()
    }
}

impl CredentialStore for MemoryStore {
    fn save(&self, refresh_token: &Secret) -> Result<(), StoreError> {
        *self.0.lock().unwrap() = Some(refresh_token.expose().to_owned());
        Ok(())
    }

    fn load(&self) -> Result<Option<Secret>, StoreError> {
        Ok(self
            .stored()
            .map(|value| Secret::new(value).expect("the test stores no empty value")))
    }

    fn delete(&self) -> Result<(), StoreError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

fn manager(server: &MockServer, store: &MemoryStore) -> TokenManager {
    let mut endpoints = Endpoints::production();
    for service in [
        Service::MicrosoftLogin,
        Service::XboxUserAuth,
        Service::XboxXsts,
        Service::XhomeStreaming,
    ] {
        endpoints = endpoints.with_base_url(service, &server.uri()).unwrap();
    }
    let client = AuthClient::new(ClientId::new("0000-test-client").unwrap(), endpoints).unwrap();
    TokenManager::new(client, Box::new(store.clone()), Arc::new(now))
}

fn xbox_token(token: &str, not_after: &str) -> Value {
    json!({
        "IssueInstant": "2026-12-10T12:34:56.0000000Z",
        "NotAfter": not_after,
        "Token": token,
        "DisplayClaims": { "xui": [{ "uhs": USER_HASH }] }
    })
}

/// Mounts an answer for requests to `request_path` whose body holds
/// `body_part`, and requires exactly `times` such requests.
async fn mount(
    server: &MockServer,
    request_path: &str,
    body_part: &str,
    response: ResponseTemplate,
    times: u64,
) {
    Mock::given(method("POST"))
        .and(path(request_path))
        .and(body_string_contains(body_part))
        .respond_with(response)
        .expect(times)
        .mount(server)
        .await;
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

fn microsoft_tokens() -> ResponseTemplate {
    ok(json!({
        "token_type": "Bearer",
        "expires_in": 3600,
        "access_token": ACCESS_TOKEN,
        "refresh_token": REFRESH_TOKEN
    }))
}

async fn mount_device_code(server: &MockServer, times: u64) {
    mount(
        server,
        DEVICE_CODE_PATH,
        "client_id",
        ok(json!({
            "device_code": DEVICE_CODE,
            "user_code": "ABCD1234",
            "verification_uri": "https://login.example.test/device",
            "expires_in": 900,
            "interval": 5
        })),
        times,
    )
    .await;
}

/// Mounts the requests from the Xbox user token to the streaming token.
async fn mount_xbox_chain(server: &MockServer) {
    mount(
        server,
        "/user/authenticate",
        ACCESS_TOKEN,
        ok(xbox_token(USER_TOKEN, "2026-12-24T12:34:56.0000000Z")),
        1,
    )
    .await;
    mount(
        server,
        "/xsts/authorize",
        "http://xboxlive.com",
        ok(xbox_token(WEB_TOKEN, "2026-12-11T04:34:56.0000000Z")),
        1,
    )
    .await;
    mount(
        server,
        "/xsts/authorize",
        "http://gssv.xboxlive.com/",
        ok(xbox_token(GSSV_TOKEN, "2026-12-11T05:34:56.0000000Z")),
        1,
    )
    .await;
    mount(
        server,
        "/v2/login/user",
        GSSV_TOKEN,
        ok(json!({
            "gsToken": STREAMING_TOKEN,
            "durationInSeconds": 14400,
            "offeringSettings": { "regions": [
                { "name": "RegionOne", "baseUri": "https://one.example.test", "isDefault": false },
                { "name": "RegionTwo", "baseUri": "https://two.example.test", "isDefault": true }
            ] }
        })),
        1,
    )
    .await;
}

async fn run(server: &MockServer, store: &MemoryStore) -> (Result<(), SignInError>, String) {
    let mut output = Vec::new();
    let result = sign_in(&manager(server, store), |_| ready(()), now, &mut output).await;
    (result, String::from_utf8(output).unwrap())
}

fn assert_no_secret_in(output: &str) {
    for hidden in HIDDEN {
        assert!(!output.contains(hidden), "{hidden} leaked into: {output}");
    }
}

#[tokio::test]
async fn a_first_sign_in_prints_the_code_and_stores_the_sign_in() {
    let server = MockServer::start().await;
    mount_device_code(&server, 1).await;
    mount(&server, TOKEN_PATH, DEVICE_CODE, microsoft_tokens(), 1).await;
    mount_xbox_chain(&server).await;
    let store = MemoryStore::default();

    let (result, output) = run(&server, &store).await;

    result.unwrap();
    assert_eq!(
        output,
        format!(
            "To sign in, open https://login.example.test/device in a browser on any device and enter the code ABCD1234\n\
             The code works until 2026-12-10 12:49:56 UTC. Waiting for the sign-in.\n\
             \n\
             Signed in. The sign-in is stored in the credential store of the system.\n\
             {EXPIRY_LINES}"
        )
    );
    assert_no_secret_in(&output);
    assert_eq!(store.stored().as_deref(), Some(REFRESH_TOKEN));
}

#[tokio::test]
async fn a_later_run_signs_in_from_the_stored_sign_in() {
    let server = MockServer::start().await;
    mount_device_code(&server, 0).await;
    mount(
        &server,
        TOKEN_PATH,
        &format!("refresh_token={STORED_REFRESH_TOKEN}"),
        microsoft_tokens(),
        1,
    )
    .await;
    mount_xbox_chain(&server).await;
    let store = MemoryStore::holding(STORED_REFRESH_TOKEN);

    let (result, output) = run(&server, &store).await;

    result.unwrap();
    assert_eq!(
        output,
        format!("Signed in with the stored sign-in. No code is needed.\n{EXPIRY_LINES}")
    );
    assert_no_secret_in(&output);
    assert_eq!(store.stored().as_deref(), Some(REFRESH_TOKEN));
}

#[tokio::test]
async fn a_stored_sign_in_that_no_longer_works_leads_to_a_new_sign_in() {
    let server = MockServer::start().await;
    mount(
        &server,
        TOKEN_PATH,
        &format!("refresh_token={STORED_REFRESH_TOKEN}"),
        ResponseTemplate::new(400).set_body_json(json!({ "error": "invalid_grant" })),
        1,
    )
    .await;
    mount_device_code(&server, 1).await;
    mount(&server, TOKEN_PATH, DEVICE_CODE, microsoft_tokens(), 1).await;
    mount_xbox_chain(&server).await;
    let store = MemoryStore::holding(STORED_REFRESH_TOKEN);

    let (result, output) = run(&server, &store).await;

    result.unwrap();
    assert!(
        output.starts_with("The stored sign-in no longer works.\nTo sign in, open "),
        "{output}"
    );
    assert!(output.ends_with(EXPIRY_LINES), "{output}");
    assert_no_secret_in(&output);
    assert_eq!(store.stored().as_deref(), Some(REFRESH_TOKEN));
}

#[tokio::test]
async fn a_declined_sign_in_stops_after_the_code_was_printed() {
    let server = MockServer::start().await;
    mount_device_code(&server, 1).await;
    mount(
        &server,
        TOKEN_PATH,
        DEVICE_CODE,
        ResponseTemplate::new(400).set_body_json(json!({ "error": "authorization_declined" })),
        1,
    )
    .await;
    let store = MemoryStore::default();

    let (result, output) = run(&server, &store).await;

    assert!(
        matches!(result, Err(SignInError::Auth(AuthError::SignInDeclined))),
        "{result:?}"
    );
    assert!(output.contains("enter the code ABCD1234"), "{output}");
    assert!(!output.contains("expires at"), "{output}");
    assert_eq!(store.stored(), None);
}
