//! The capture of the replies of the token chain. Every value is made up.

mod support;

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use seriousx_auth::{AuthClient, AuthError, Offering, Secret};
use support::*;
use wiremock::{
    Mock, MockServer,
    matchers::{body_string_contains, method, path},
};

type Captured = Arc<Mutex<Vec<(&'static str, Vec<u8>)>>>;

/// Every value of the replies that is a secret or names the account.
const SECRETS: &[&str] = &[
    DEVICE_CODE,
    "ABCD1234",
    ACCESS_TOKEN,
    REFRESH_ONE,
    USER_TOKEN,
    WEB_TOKEN,
    GSSV_TOKEN,
    STREAMING_TOKEN,
    MSAL_TOKEN,
    "0000000000000000001",
];

fn capturing(client: AuthClient) -> (AuthClient, Captured) {
    let captured = Captured::default();
    let sink = Arc::clone(&captured);
    let client = client.with_reply_capture(move |name, body| {
        sink.lock().unwrap().push((name, body.to_vec()));
    });
    (client, captured)
}

fn names(captured: &Captured) -> Vec<&'static str> {
    captured
        .lock()
        .unwrap()
        .iter()
        .map(|(name, _)| *name)
        .collect()
}

fn body(captured: &Captured, index: usize) -> Value {
    serde_json::from_slice(&captured.lock().unwrap()[index].1).unwrap()
}

#[tokio::test]
async fn each_reply_of_the_chain_is_handed_over_by_name_without_its_secrets() {
    let server = MockServer::start().await;
    // One poll before the user has signed in.
    Mock::given(method("POST"))
        .and(path(TOKEN_PATH))
        .and(body_string_contains("device_code="))
        .respond_with(oauth_error("authorization_pending"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    mount_sign_in(&server).await;
    mount_chain(
        &server,
        ChainCounts {
            user: 1,
            web: 1,
            gssv: 1,
            streaming: 1,
        },
    )
    .await;
    mount(
        &server,
        MSAL_PATH,
        &format!("refresh_token={REFRESH_ONE}"),
        ok(json!({ "access_token": MSAL_TOKEN })),
        1,
    )
    .await;
    let (client, captured) = capturing(client(&server));
    let manager = manager_with(client, &MemoryStore::default(), &TestClock::at_start());

    sign_in(&manager).await;
    manager.web_token().await.unwrap();
    manager.streaming_token(Offering::Home).await.unwrap();
    manager.msal_token().await.unwrap();

    assert_eq!(
        names(&captured),
        [
            "device-code",
            "device-code-token",
            "device-code-token",
            "xbox-user-token",
            "xsts-token-web",
            "xsts-token-gssv",
            "streaming-token",
            "msal-token",
        ]
    );
    for (name, body) in captured.lock().unwrap().iter() {
        let text = String::from_utf8_lossy(body);
        for secret in SECRETS {
            assert!(!text.contains(secret), "{name} holds {secret}");
        }
    }
    assert_eq!(
        body(&captured, 0),
        json!({
            "device_code": "xxxx-xxxxxx-xxxx",
            "user_code": "XXXX0000",
            "verification_uri": "https://login.example.test/device",
            "expires_in": 900,
            "interval": 5
        })
    );
    assert_eq!(
        body(&captured, 1),
        json!({ "error": "authorization_pending" })
    );
    assert_eq!(
        body(&captured, 4)["NotAfter"],
        json!("2026-12-11T04:34:56.0000000Z")
    );
    assert_eq!(
        body(&captured, 6)["offeringSettings"]["regions"][0]["baseUri"],
        json!("https://one.example.test")
    );
}

#[tokio::test]
async fn a_reply_that_is_a_failure_is_handed_over_too() {
    let server = MockServer::start().await;
    mount(
        &server,
        TOKEN_PATH,
        "grant_type=refresh_token",
        oauth_error("invalid_grant"),
        1,
    )
    .await;
    let (client, captured) = capturing(client(&server));

    let result = client
        .refresh_microsoft_tokens(&Secret::new(REFRESH_ONE.to_owned()).unwrap())
        .await;

    assert!(matches!(result, Err(AuthError::RefreshRejected { .. })));
    assert_eq!(names(&captured), ["microsoft-refresh"]);
    assert_eq!(body(&captured, 0), json!({ "error": "invalid_grant" }));
}
