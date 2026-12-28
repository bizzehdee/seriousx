//! The Xbox user token and XSTS requests against a local server. Every value is made up.

use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use seriousx_auth::{
    AuthClient, AuthError, ClientId, Endpoints, RelyingParty, Secret, Service, XboxToken,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path},
};

const ACCESS_TOKEN: &str = "fake-access-token";
const USER_TOKEN: &str = "fake-user-token";
const XSTS_TOKEN: &str = "fake-xsts-token";
const USER_HASH: &str = "0000000000000000001";
const NOT_AFTER: &str = "2026-12-10T12:34:56.1234567Z";
const NOT_AFTER_UNIX_SECS: u64 = 1_796_906_096;

const USER_AUTHENTICATE_PATH: &str = "/user/authenticate";
const XSTS_AUTHORIZE_PATH: &str = "/xsts/authorize";

fn client(server: &MockServer) -> AuthClient {
    let endpoints = Endpoints::production()
        .with_base_url(Service::XboxUserAuth, &server.uri())
        .unwrap()
        .with_base_url(Service::XboxXsts, &server.uri())
        .unwrap();
    AuthClient::new(ClientId::new("0000-test-client").unwrap(), endpoints).unwrap()
}

fn secret(value: &str) -> Secret {
    Secret::new(value.to_owned()).unwrap()
}

fn token_body(token: &str) -> Value {
    json!({
        "IssueInstant": "2026-12-09T12:34:56.1234567Z",
        "NotAfter": NOT_AFTER,
        "Token": token,
        "DisplayClaims": { "xui": [{ "uhs": USER_HASH }] }
    })
}

fn user_token() -> XboxToken {
    XboxToken {
        token: secret(USER_TOKEN),
        user_hash: USER_HASH.to_owned(),
        xuid: None,
        gamertag: None,
        not_after: SystemTime::UNIX_EPOCH,
    }
}

async fn mount(server: &MockServer, request_path: &str, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(request_path))
        .respond_with(response)
        .mount(server)
        .await;
}

#[tokio::test]
async fn the_user_token_request_sends_the_access_token_as_an_rps_ticket() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(USER_AUTHENTICATE_PATH))
        .and(header("x-xbl-contract-version", "1"))
        .and(body_json(json!({
            "Properties": {
                "AuthMethod": "RPS",
                "RpsTicket": format!("d={ACCESS_TOKEN}"),
                "SiteName": "user.auth.xboxlive.com"
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(token_body(USER_TOKEN)))
        .expect(1)
        .mount(&server)
        .await;

    let token = client(&server)
        .request_xbox_user_token(&secret(ACCESS_TOKEN))
        .await
        .unwrap();

    assert_eq!(token.token.expose(), USER_TOKEN);
    assert_eq!(token.user_hash, USER_HASH);
    assert_eq!(
        token.not_after,
        SystemTime::UNIX_EPOCH + Duration::from_secs(NOT_AFTER_UNIX_SECS)
    );
}

#[tokio::test]
async fn the_xsts_request_sends_the_user_token_and_the_relying_party() {
    for (relying_party, expected) in [
        (RelyingParty::Web, "http://xboxlive.com"),
        (RelyingParty::Gssv, "http://gssv.xboxlive.com/"),
        (RelyingParty::Licensing, "http://licensing.xboxlive.com"),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(XSTS_AUTHORIZE_PATH))
            .and(header("x-xbl-contract-version", "1"))
            .and(header("ms-cv", "0"))
            .and(body_json(json!({
                "Properties": { "SandboxId": "RETAIL", "UserTokens": [USER_TOKEN] },
                "RelyingParty": expected,
                "TokenType": "JWT"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(token_body(XSTS_TOKEN)))
            .expect(1)
            .mount(&server)
            .await;

        let token = client(&server)
            .request_xsts_token(&user_token(), relying_party)
            .await
            .unwrap();

        assert_eq!(token.token.expose(), XSTS_TOKEN, "{expected}");
        assert_eq!(token.user_hash, USER_HASH);
    }
}

#[tokio::test]
async fn an_unauthorised_answer_is_reported_with_its_status_and_service() {
    let server = MockServer::start().await;
    mount(&server, XSTS_AUTHORIZE_PATH, ResponseTemplate::new(401)).await;

    let error = client(&server)
        .request_xsts_token(&user_token(), RelyingParty::Web)
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            AuthError::UnexpectedStatus {
                service: Service::XboxXsts,
                status: 401
            }
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn unsafe_values_in_the_response_are_rejected() {
    let mut no_claims = token_body(USER_TOKEN);
    no_claims["DisplayClaims"]["xui"] = json!([]);
    let mut control_character = token_body(USER_TOKEN);
    control_character["DisplayClaims"]["xui"][0]["uhs"] = json!("12\r\n34");
    let mut offset = token_body(USER_TOKEN);
    offset["NotAfter"] = json!("2026-12-10T12:34:56+01:00");

    for (body, field) in [
        (no_claims, "DisplayClaims"),
        (control_character, "DisplayClaims"),
        (offset, "NotAfter"),
    ] {
        let server = MockServer::start().await;
        mount(
            &server,
            USER_AUTHENTICATE_PATH,
            ResponseTemplate::new(200).set_body_json(body),
        )
        .await;

        let error = client(&server)
            .request_xbox_user_token(&secret(ACCESS_TOKEN))
            .await
            .unwrap_err();

        assert!(
            matches!(error, AuthError::InvalidField { field: reported, .. } if reported == field),
            "{field} gave {error:?}"
        );
    }
}

#[tokio::test]
async fn no_token_or_user_hash_appears_in_debug_or_error_text() {
    let server = MockServer::start().await;
    mount(
        &server,
        USER_AUTHENTICATE_PATH,
        ResponseTemplate::new(200).set_body_json(token_body(USER_TOKEN)),
    )
    .await;
    let mut wrong_type = token_body(XSTS_TOKEN);
    wrong_type["NotAfter"] = json!(1);
    mount(
        &server,
        XSTS_AUTHORIZE_PATH,
        ResponseTemplate::new(200).set_body_json(wrong_type),
    )
    .await;
    let client = client(&server);

    let token = client
        .request_xbox_user_token(&secret(ACCESS_TOKEN))
        .await
        .unwrap();
    let error = client
        .request_xsts_token(&token, RelyingParty::Gssv)
        .await
        .unwrap_err();

    let text = format!("{token:?} {error} {error:?}");
    for hidden in [USER_TOKEN, XSTS_TOKEN, USER_HASH] {
        assert!(!text.contains(hidden), "{hidden} leaked into: {text}");
    }
}

#[tokio::test]
async fn the_xuid_of_the_claims_is_kept_when_it_is_digits() {
    for (xid, expected) in [
        (Some(json!("2533274800000000")), Some("2533274800000000")),
        (None, None),
        (Some(json!("25332/../x")), None),
        (Some(json!("")), None),
    ] {
        let server = MockServer::start().await;
        let mut body = token_body(XSTS_TOKEN);
        if let Some(xid) = xid {
            body["DisplayClaims"]["xui"][0]["xid"] = xid;
        }
        mount(
            &server,
            XSTS_AUTHORIZE_PATH,
            ResponseTemplate::new(200).set_body_json(body),
        )
        .await;

        let token = client(&server)
            .request_xsts_token(&user_token(), RelyingParty::Web)
            .await
            .unwrap();

        assert_eq!(token.xuid.as_deref(), expected);
    }
}
