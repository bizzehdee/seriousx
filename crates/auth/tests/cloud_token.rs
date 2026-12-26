//! The streaming token of Xbox Cloud Gaming, beside that of the consoles
//! (#234). Each service is a local server of its own. Every value is made up.

mod support;

use std::{future::ready, time::Duration};

use serde_json::json;
use seriousx_auth::{
    AuthClient, AuthError, AuthState, CallOutcome, ClientId, Endpoints, Offering, Service,
    TokenManager,
};
use support::*;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path},
};

const CLOUD_TOKEN: &str = "fake-cloud-token";
const FREE_TOKEN: &str = "fake-free-cloud-token";

struct Servers {
    /// Sign-in and the consoles.
    main: MockServer,
    cloud: MockServer,
    free: MockServer,
}

impl Servers {
    async fn start() -> Self {
        Self {
            main: MockServer::start().await,
            cloud: MockServer::start().await,
            free: MockServer::start().await,
        }
    }

    /// A manager whose sign-in is `store`, already restored.
    async fn manager(&self, store: &MemoryStore, clock: &TestClock) -> TokenManager {
        let mut endpoints = Endpoints::production();
        for (service, server) in [
            (Service::MicrosoftLogin, &self.main),
            (Service::XboxUserAuth, &self.main),
            (Service::XboxXsts, &self.main),
            (Service::XhomeStreaming, &self.main),
            (Service::XcloudStreaming, &self.cloud),
            (Service::XcloudFreeStreaming, &self.free),
        ] {
            endpoints = endpoints.with_base_url(service, &server.uri()).unwrap();
        }
        let client = AuthClient::new(ClientId::new(CLIENT_ID).unwrap(), endpoints).unwrap();
        let manager = manager_with(client, store, clock);
        assert!(manager.restore().await.unwrap());
        manager
    }

    async fn mount_sign_in(&self, runs: u64, consoles: u64) {
        mount(
            &self.main,
            TOKEN_PATH,
            "grant_type=refresh_token",
            ok(microsoft_tokens_body(REFRESH_ONE)),
            runs,
        )
        .await;
        mount_chain(
            &self.main,
            ChainCounts {
                user: runs,
                web: 0,
                gssv: runs,
                streaming: consoles,
            },
        )
        .await;
    }
}

fn token_with(value: &str) -> ResponseTemplate {
    let mut body = streaming_token_body();
    body["gsToken"] = json!(value);
    ok(body)
}

/// Mounts the login of `offering` with its whole body, and requires exactly
/// `times` requests.
async fn mount_login(server: &MockServer, offering: &str, response: ResponseTemplate, times: u64) {
    Mock::given(method("POST"))
        .and(path(STREAMING_PATH))
        .and(header("x-gssv-client", "XboxComBrowser"))
        .and(body_json(
            json!({ "token": GSSV_TOKEN, "offeringId": offering }),
        ))
        .respond_with(response)
        .expect(times)
        .mount(server)
        .await;
}

#[tokio::test]
async fn each_offering_has_a_token_of_its_own() {
    let servers = Servers::start().await;
    servers.mount_sign_in(1, 1).await;
    mount_login(&servers.cloud, "xgpuweb", token_with(CLOUD_TOKEN), 1).await;
    mount_login(&servers.free, "xgpuwebf2p", token_with(FREE_TOKEN), 0).await;
    let manager = servers
        .manager(&MemoryStore::holding(REFRESH_ONE), &TestClock::at_start())
        .await;

    // Twice, so that a token that is not held would be requested again.
    for _ in 0..2 {
        let home = manager.streaming_token(Offering::Home).await.unwrap();
        let cloud = manager.streaming_token(Offering::Cloud).await.unwrap();
        assert_eq!(home.token.expose(), STREAMING_TOKEN);
        assert_eq!(cloud.token.expose(), CLOUD_TOKEN);
    }
}

#[tokio::test]
async fn each_token_is_renewed_when_it_expires() {
    let servers = Servers::start().await;
    servers.mount_sign_in(1, 1).await;
    mount_login(&servers.cloud, "xgpuweb", token_with(CLOUD_TOKEN), 2).await;
    let clock = TestClock::at_start();
    let manager = servers
        .manager(&MemoryStore::holding(REFRESH_ONE), &clock)
        .await;
    manager.streaming_token(Offering::Cloud).await.unwrap();

    clock.advance(STREAMING_LIFETIME - Duration::from_secs(600));
    manager.streaming_token(Offering::Home).await.unwrap();
    clock.advance(Duration::from_secs(600));

    // The cloud token has expired, and the consoles' has not.
    manager.streaming_token(Offering::Cloud).await.unwrap();
    manager.streaming_token(Offering::Home).await.unwrap();
}

#[tokio::test]
async fn an_account_that_is_refused_is_asked_for_the_free_games() {
    for status in [400, 403, 404] {
        let servers = Servers::start().await;
        servers.mount_sign_in(1, 0).await;
        let refusal = ResponseTemplate::new(status);
        mount_login(&servers.cloud, "xgpuweb", refusal, 1).await;
        mount_login(&servers.free, "xgpuwebf2p", token_with(FREE_TOKEN), 1).await;
        let manager = servers
            .manager(&MemoryStore::holding(REFRESH_ONE), &TestClock::at_start())
            .await;

        let token = manager.streaming_token(Offering::Cloud).await.unwrap();

        assert_eq!(token.token.expose(), FREE_TOKEN, "{status}");
    }
}

#[tokio::test]
async fn a_failure_that_is_not_about_the_account_asks_nothing_more() {
    for status in [401, 429, 500] {
        let servers = Servers::start().await;
        servers.mount_sign_in(1, 0).await;
        let failure = ResponseTemplate::new(status);
        mount_login(&servers.cloud, "xgpuweb", failure, 1).await;
        mount_login(&servers.free, "xgpuwebf2p", token_with(FREE_TOKEN), 0).await;
        let manager = servers
            .manager(&MemoryStore::holding(REFRESH_ONE), &TestClock::at_start())
            .await;

        let error = manager.streaming_token(Offering::Cloud).await.unwrap_err();

        assert!(
            matches!(
                error,
                AuthError::UnexpectedStatus {
                    service: Service::XcloudStreaming,
                    status: found
                } if found == status
            ),
            "{error:?}"
        );
    }
}

#[tokio::test]
async fn an_account_without_cloud_gaming_keeps_its_sign_in_and_its_consoles() {
    let servers = Servers::start().await;
    servers.mount_sign_in(1, 1).await;
    mount_login(&servers.cloud, "xgpuweb", ResponseTemplate::new(403), 1).await;
    mount_login(&servers.free, "xgpuwebf2p", ResponseTemplate::new(403), 1).await;
    let store = MemoryStore::holding(REFRESH_ONE);
    let manager = servers.manager(&store, &TestClock::at_start()).await;
    manager.streaming_token(Offering::Home).await.unwrap();

    let error = manager.streaming_token(Offering::Cloud).await.unwrap_err();

    assert!(
        matches!(
            error,
            AuthError::UnexpectedStatus {
                service: Service::XcloudFreeStreaming,
                status: 403
            }
        ),
        "{error:?}"
    );
    assert_eq!(manager.state(), AuthState::SignedIn);
    assert!(store.stored().is_some());
    manager.streaming_token(Offering::Home).await.unwrap();
}

#[tokio::test]
async fn the_regions_of_the_last_cloud_token_are_known_until_the_sign_out() {
    let servers = Servers::start().await;
    servers.mount_sign_in(1, 1).await;
    mount_login(&servers.cloud, "xgpuweb", token_with(CLOUD_TOKEN), 1).await;
    let manager = servers
        .manager(&MemoryStore::holding(REFRESH_ONE), &TestClock::at_start())
        .await;

    manager.streaming_token(Offering::Home).await.unwrap();
    assert!(
        manager.cloud_regions().is_empty(),
        "the consoles' do not count"
    );

    let token = manager.streaming_token(Offering::Cloud).await.unwrap();
    let names: Vec<String> = token
        .regions
        .into_iter()
        .map(|region| region.name)
        .collect();
    assert!(!names.is_empty());
    assert_eq!(manager.cloud_regions(), names);

    manager.sign_out().await.unwrap();
    assert!(manager.cloud_regions().is_empty());
}

#[tokio::test]
async fn a_region_without_encryption_is_refused() {
    let servers = Servers::start().await;
    servers.mount_sign_in(1, 0).await;
    let mut body = streaming_token_body();
    body["offeringSettings"]["regions"][0]["baseUri"] = json!("http://one.example.test");
    mount_login(&servers.cloud, "xgpuweb", ok(body), 1).await;
    let manager = servers
        .manager(&MemoryStore::holding(REFRESH_ONE), &TestClock::at_start())
        .await;

    let error = manager.streaming_token(Offering::Cloud).await.unwrap_err();

    assert!(
        matches!(
            error,
            AuthError::InvalidField {
                service: Service::XcloudStreaming,
                field: "offeringSettings.regions.baseUri"
            }
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_cloud_call_rejected_twice_forgets_the_cloud_token_only() {
    let servers = Servers::start().await;
    // The chain runs again after each rejection, for the cloud alone.
    servers.mount_sign_in(3, 1).await;
    mount_login(&servers.cloud, "xgpuweb", token_with(CLOUD_TOKEN), 3).await;
    let store = MemoryStore::holding(REFRESH_ONE);
    let manager = servers.manager(&store, &TestClock::at_start()).await;
    manager.streaming_token(Offering::Home).await.unwrap();

    let result = manager
        .call_with_streaming_token(Offering::Cloud, |_| ready(CallOutcome::<()>::Unauthorized))
        .await;

    assert!(matches!(result, Err(AuthError::Unauthorized)), "{result:?}");
    assert_eq!(manager.state(), AuthState::SignedIn);
    assert!(store.stored().is_some());
    // The consoles' token is still held, and the cloud's is not.
    manager.streaming_token(Offering::Home).await.unwrap();
    manager.streaming_token(Offering::Cloud).await.unwrap();
}
