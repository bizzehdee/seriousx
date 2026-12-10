//! The refresh request against a local server. Every value is made up.

use std::time::Duration;

use serde_json::json;
use seriousx_auth::{AuthClient, AuthError, ClientId, Endpoints, Secret, Service};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_string_contains, headers, method, path},
};

const CLIENT_ID: &str = "0000-test-client";
const OLD_REFRESH_TOKEN: &str = "fake-refresh-token-old";
const NEW_REFRESH_TOKEN: &str = "fake-refresh-token-new";
const ACCESS_TOKEN: &str = "fake-access-token";
const TOKEN_PATH: &str = "/consumers/oauth2/v2.0/token";

fn client(server: &MockServer) -> AuthClient {
    let endpoints = Endpoints::production()
        .with_base_url(Service::MicrosoftLogin, &server.uri())
        .unwrap();
    AuthClient::new(ClientId::new(CLIENT_ID).unwrap(), endpoints).unwrap()
}

fn old_refresh_token() -> Secret {
    Secret::new(OLD_REFRESH_TOKEN.to_owned()).unwrap()
}

#[tokio::test]
async fn sends_the_refresh_token_and_returns_the_new_tokens() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(TOKEN_PATH))
        .and(headers(
            "cache-control",
            vec!["no-store", "must-revalidate", "no-cache"],
        ))
        .and(body_string_contains(format!("client_id={CLIENT_ID}")))
        .and(body_string_contains("grant_type=refresh_token"))
        .and(body_string_contains(format!(
            "refresh_token={OLD_REFRESH_TOKEN}"
        )))
        .and(body_string_contains(
            "scope=xboxlive.signin+openid+profile+offline_access",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "token_type": "Bearer",
            "expires_in": 3600,
            "access_token": ACCESS_TOKEN,
            "refresh_token": NEW_REFRESH_TOKEN
        })))
        .expect(1)
        .mount(&server)
        .await;

    let tokens = client(&server)
        .refresh_microsoft_tokens(&old_refresh_token())
        .await
        .unwrap();

    assert_eq!(tokens.access_token.expose(), ACCESS_TOKEN);
    assert_eq!(tokens.refresh_token.expose(), NEW_REFRESH_TOKEN);
    assert_eq!(tokens.expires_in, Duration::from_secs(3600));
}

#[tokio::test]
async fn a_bad_request_answer_means_the_refresh_token_no_longer_works() {
    for (body, expected_code) in [
        (
            json!({ "error": "invalid_grant", "note": OLD_REFRESH_TOKEN }),
            "invalid_grant",
        ),
        (json!({ "error": "Not A Plain Code!" }), "unrecognised"),
        (json!("not an object"), "unrecognised"),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(TOKEN_PATH))
            .respond_with(ResponseTemplate::new(400).set_body_json(body))
            .mount(&server)
            .await;

        let error = client(&server)
            .refresh_microsoft_tokens(&old_refresh_token())
            .await
            .unwrap_err();

        assert!(
            matches!(&error, AuthError::RefreshRejected { code } if code == expected_code),
            "{error:?}"
        );
        assert!(!format!("{error} {error:?}").contains(OLD_REFRESH_TOKEN));
    }
}

#[tokio::test]
async fn a_server_failure_is_not_a_rejection() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(TOKEN_PATH))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;

    let error = client(&server)
        .refresh_microsoft_tokens(&old_refresh_token())
        .await
        .unwrap_err();

    assert!(
        matches!(error, AuthError::UnexpectedStatus { status: 503, .. }),
        "{error:?}"
    );
}
