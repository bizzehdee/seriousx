//! The MSAL token request against a local server. Every value is made up.

use serde_json::json;
use seriousx_auth::{AuthClient, AuthError, ClientId, Endpoints, Secret, Service};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_string_contains, method, path},
};

const CLIENT_ID: &str = "0000-test-client";
const REFRESH_TOKEN: &str = "fake-refresh-token";
const NEW_REFRESH_TOKEN: &str = "fake-new-refresh-token";
const MSAL_TOKEN: &str = "fake-msal-token";
const TOKEN_PATH: &str = "/oauth20_token.srf";

fn client(server: &MockServer) -> AuthClient {
    let endpoints = Endpoints::production()
        .with_base_url(Service::MicrosoftLive, &server.uri())
        .unwrap();
    AuthClient::new(ClientId::new(CLIENT_ID).unwrap(), endpoints).unwrap()
}

fn refresh_token() -> Secret {
    Secret::new(REFRESH_TOKEN.to_owned()).unwrap()
}

#[tokio::test]
async fn exchanges_the_refresh_token_for_an_msal_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(TOKEN_PATH))
        .and(body_string_contains(format!("client_id={CLIENT_ID}")))
        .and(body_string_contains(
            "scope=service%3A%3Ahttp%3A%2F%2FPassport.NET%2Fpurpose%3A%3APURPOSE_XBOX_CLOUD_CONSOLE_TRANSFER_TOKEN",
        ))
        .and(body_string_contains("grant_type=refresh_token"))
        .and(body_string_contains(format!("refresh_token={REFRESH_TOKEN}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": MSAL_TOKEN,
            "refresh_token": NEW_REFRESH_TOKEN,
            "user_id": "0000000000000001",
            "token_type": "bearer",
            "expires_in": 900
        })))
        .expect(1)
        .mount(&server)
        .await;

    let token = client(&server)
        .request_msal_token(&refresh_token())
        .await
        .unwrap();

    assert_eq!(token.token.expose(), MSAL_TOKEN);
    assert!(!format!("{token:?}").contains(MSAL_TOKEN));
}

#[tokio::test]
async fn a_rejected_request_is_reported_with_its_status_and_service() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(TOKEN_PATH))
        .respond_with(
            ResponseTemplate::new(400)
                .set_body_json(json!({ "error": "invalid_grant", "note": REFRESH_TOKEN })),
        )
        .mount(&server)
        .await;

    let error = client(&server)
        .request_msal_token(&refresh_token())
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            AuthError::UnexpectedStatus {
                service: Service::MicrosoftLive,
                status: 400
            }
        ),
        "{error:?}"
    );
    assert!(!format!("{error} {error:?}").contains(REFRESH_TOKEN));
}

#[tokio::test]
async fn a_malformed_answer_does_not_show_a_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(TOKEN_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "access_token": 1, "refresh_token": NEW_REFRESH_TOKEN })),
        )
        .mount(&server)
        .await;

    let error = client(&server)
        .request_msal_token(&refresh_token())
        .await
        .unwrap_err();

    assert!(
        matches!(error, AuthError::InvalidResponse { .. }),
        "{error:?}"
    );
    assert!(!format!("{error} {error:?}").contains(NEW_REFRESH_TOKEN));
}
