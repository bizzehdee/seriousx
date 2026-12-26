//! The cloud's games and a live session of one against a local server
//! (#235, #236). Every value
//! is made up.

mod support;

use std::{sync::Arc, time::Duration};

use serde_json::json;
use seriousx_app::cloud_library::{self, CloudLibrary};
use seriousx_app::live_session::{
    Ending, FrameSink, LiveOptions, Received, Stage, Wants, run_live,
};
use seriousx_core::{
    Channel, EncodedVideoFrame, IceCandidate, Transport, TransportError, TransportEvent,
};
use seriousx_signalling::{Queue, SignallingClient};
use support::{
    auth::{
        ACCESS_TOKEN, GSSV_PARTY, GSSV_TOKEN, MemoryStore, REFRESH_ONE, STREAMING_PATH, TOKEN_PATH,
        TestClock, USER_NOT_AFTER, USER_PATH, USER_TOKEN, XSTS_NOT_AFTER, XSTS_PATH, manager,
        microsoft_tokens_body, mount, ok, streaming_token_body, xbox_token_body,
    },
    state,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, body_partial_json, method, path},
};

const SESSION: &str = "/v5/sessions/cloud/00000000-0000-0000-0000-000000000000";
const TITLE_ID: &str = "MADEUPGAME";
/// Longer than any test may take.
const LONG: Duration = Duration::from_secs(30);

/// A transport that never connects.
struct Silent;

impl Transport for Silent {
    fn create_offer(&mut self) -> Result<String, TransportError> {
        Ok("v=0\r\ns=offer\r\n".to_owned())
    }

    fn accept_answer(&mut self, _: &str) -> Result<(), TransportError> {
        Ok(())
    }

    fn local_candidates(&self) -> Vec<IceCandidate> {
        Vec::new()
    }

    fn add_remote_candidate(&mut self, _: &IceCandidate) -> Result<(), TransportError> {
        Ok(())
    }

    fn send(&mut self, _: Channel, _: &[u8]) -> Result<(), TransportError> {
        Ok(())
    }

    fn request_keyframe(&mut self) -> Result<(), TransportError> {
        Ok(())
    }

    async fn next_event(&mut self) -> Result<TransportEvent, TransportError> {
        std::future::pending().await
    }
}

/// Notes what it is told, and ends the session through `leave` once the
/// queue, or else the stage `leave_at`, is told.
struct Leaving {
    leave_at: Option<Stage>,
    leave: Option<tokio::sync::oneshot::Sender<()>>,
    queues: Vec<Queue>,
    stages: Vec<Stage>,
}

impl Leaving {
    fn leave(&mut self) {
        if let Some(leave) = self.leave.take() {
            leave.send(()).unwrap();
        }
    }
}

impl FrameSink for Leaving {
    type Error = std::io::Error;

    fn take(&mut self, _: EncodedVideoFrame) -> Result<Wants, std::io::Error> {
        Ok(Wants::Nothing)
    }

    fn waiting(&mut self) -> Result<bool, std::io::Error> {
        Ok(true)
    }

    fn queue(&mut self, queue: Queue) {
        self.queues.push(queue);
        if self.leave_at.is_none() {
            self.leave();
        }
    }

    fn stage(&mut self, stage: Stage) {
        self.stages.push(stage);
        if self.leave_at == Some(stage) {
            self.leave();
        }
    }
}

async fn cloud_client(server: &MockServer) -> SignallingClient {
    for (path, body_part, body) in [
        (
            TOKEN_PATH,
            "grant_type=refresh_token",
            microsoft_tokens_body(REFRESH_ONE),
        ),
        (
            USER_PATH,
            ACCESS_TOKEN,
            xbox_token_body(USER_TOKEN, USER_NOT_AFTER),
        ),
        (
            XSTS_PATH,
            GSSV_PARTY,
            xbox_token_body(GSSV_TOKEN, XSTS_NOT_AFTER),
        ),
        (STREAMING_PATH, "xgpuweb", streaming_token_body()),
    ] {
        mount(server, path, body_part, ok(body), 1).await;
    }
    let store = MemoryStore::holding(REFRESH_ONE);
    let manager = Arc::new(manager(server, &store, &TestClock::at_start()));
    assert!(manager.restore().await.unwrap());
    SignallingClient::for_cloud(manager)
        .unwrap()
        .with_base_url(&server.uri())
        .unwrap()
}

/// Mounts the start of the session, its `state`, which stays, and the one
/// request that must end it.
async fn mount_session(server: &MockServer, session_state: &str) {
    Mock::given(method("POST"))
        .and(path("/v5/sessions/cloud/play"))
        .and(body_partial_json(
            json!({ "titleId": TITLE_ID, "serverId": "" }),
        ))
        .respond_with(ok(json!({ "sessionPath": &SESSION[1..] })))
        .expect(1)
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("{SESSION}/state")))
        .respond_with(ok(state(session_state)))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v1/waittime/{TITLE_ID}")))
        .respond_with(ok(json!({ "estimatedTotalWaitTimeInSeconds": 90 })))
        .mount(server)
        .await;
    // The answer to the offer does not come.
    Mock::given(method("POST"))
        .and(path(format!("{SESSION}/sdp")))
        .respond_with(ResponseTemplate::new(202))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("{SESSION}/sdp")))
        .respond_with(ResponseTemplate::new(204))
        .mount(server)
        .await;
    Mock::given(method("DELETE"))
        .and(path(SESSION))
        .respond_with(ResponseTemplate::new(202))
        .expect(1)
        .mount(server)
        .await;
}

/// Runs a session whose user leaves as `Leaving` says.
async fn left(session_state: &str, leave_at: Option<Stage>) -> (Received, Leaving, String) {
    let server = MockServer::start().await;
    let client = cloud_client(&server).await;
    mount_session(&server, session_state).await;
    let (leave, left) = tokio::sync::oneshot::channel();
    let mut sink = Leaving {
        leave_at,
        leave: Some(leave),
        queues: Vec::new(),
        stages: Vec::new(),
    };
    let (mut transport, mut out) = (Silent, Vec::new());
    let session = run_live(
        &client,
        &mut transport,
        &LiveOptions {
            console: None,
            ask_console: None,
            cloud_title: Some(TITLE_ID),
            timeout: LONG,
            keepalive_interval: LONG,
            keyframe_interval: LONG,
            figures_interval: LONG,
            console_messages: None,
            connected_note: "Connected.",
        },
        &mut sink,
        None,
        async {
            left.await.unwrap();
        },
        &mut out,
    );
    let received = tokio::time::timeout(LONG / 3, session)
        .await
        .expect("leaving ends the session at once")
        .unwrap();
    (received, sink, String::from_utf8(out).unwrap())
}

#[tokio::test]
async fn leaving_the_queue_stops_the_session_at_the_service_once() {
    let (received, sink, out) = left("WaitingForResources", None).await;

    assert_eq!(received.ending, Ending::Stopped);
    assert_eq!(sink.queues, [Queue::Waiting(Some(Duration::from_secs(90)))]);
    assert_eq!(sink.stages, [Stage::Starting]);
    assert_eq!(out, "Starting a cloud session.\nThe session is stopped.\n");
}

#[tokio::test]
async fn leaving_while_the_session_connects_stops_it_too() {
    let (received, sink, out) = left("Provisioned", Some(Stage::Connecting)).await;

    assert_eq!(received.ending, Ending::Stopped);
    assert_eq!(sink.queues, []);
    assert_eq!(sink.stages, [Stage::Starting, Stage::Connecting]);
    assert_eq!(
        out,
        "Starting a cloud session.\n\
         The session is ready. Connecting to the server.\n\
         The session is stopped.\n"
    );
}

/// Mounts the account's games, those played last, and the catalogue, which
/// is asked for `named` once.
async fn mount_games(server: &MockServer, titles: &[(&str, &str)], named: serde_json::Value) {
    let entries: Vec<_> = titles
        .iter()
        .map(|(title_id, product_id)| {
            json!({ "titleId": title_id,
                "details": { "productId": product_id, "hasEntitlement": true } })
        })
        .collect();
    for (request, body) in [
        ("/v2/titles", json!({ "results": entries })),
        (
            "/v2/titles/mru",
            json!({ "results": [{ "titleId": "GONE" }, { "titleId": TITLE_ID }] }),
        ),
    ] {
        Mock::given(method("GET"))
            .and(path(request))
            .respond_with(ok(body))
            .up_to_n_times(1)
            .expect(1)
            .mount(server)
            .await;
    }
    let art = json!({ "URL": "//store-images.s-microsoft.com/image/made.up" });
    Mock::given(method("POST"))
        .and(path("/v3/products"))
        .and(body_json(json!({ "Products": named })))
        .respond_with(ok(json!({ "Products": {
            "9AAA": { "ProductTitle": "zebra Run", "Image_Tile": art, "XboxTitleId": "7" },
            "9DDD": { "ProductTitle": "Mole Hill", "Image_Tile": art, "XboxTitleId": "7" },
            "9BBB": { "ProductTitle": "Contoso Racing", "Image_Tile": art, "XboxTitleId": "7" },
            "9CCC": { "ProductTitle": "Apple Farm", "Image_Tile": art, "XboxTitleId": "7" },
            "9EEE": { "ProductTitle": "Beta Quest", "Image_Tile": art, "XboxTitleId": "7" },
        } })))
        .up_to_n_times(1)
        .expect(1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn the_games_are_listed_kept_and_one_is_found_and_started() {
    let server = MockServer::start().await;
    let client = cloud_client(&server).await;
    let folder = std::env::temp_dir().join(format!("seriousx-cloud-list-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let library = CloudLibrary::new()
        .unwrap()
        .with_catalog_url(&server.uri())
        .unwrap()
        .in_folder(&folder);

    mount_games(
        &server,
        &[
            ("ZEBRA", "9AAA"),
            (TITLE_ID, "9BBB"),
            ("APPLE", "9CCC"),
            ("MOLE", "9DDD"),
        ],
        json!(["9AAA", "9BBB", "9CCC", "9DDD"]),
    )
    .await;
    let games = library.refresh(&client).await.unwrap();

    let mut out = Vec::new();
    cloud_library::write_games(&games, &mut out).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Contoso Racing\nApple Farm\nMole Hill\nzebra Run\n",
        "the last played first, then by name"
    );
    assert_eq!(library.kept(), games);
    let game = cloud_library::find_game(&games, "contoso racing").unwrap();
    assert_eq!(game.title_id, TITLE_ID);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let file = std::fs::metadata(folder.join("cloud-library.json")).unwrap();
        assert_eq!(file.permissions().mode() & 0o777, 0o600);
    }

    // The next time only the names not known yet are asked for, and a game
    // that the account may no longer play goes.
    mount_games(
        &server,
        &[
            (TITLE_ID, "9BBB"),
            ("MOLE", "9DDD"),
            ("BETA", "9EEE"),
            ("NONAME", "9FFF"),
        ],
        json!(["9EEE", "9FFF"]),
    )
    .await;
    let games = library.refresh(&client).await.unwrap();
    let names: Vec<_> = games.iter().map(|game| game.name.as_str()).collect();
    assert_eq!(names, ["Contoso Racing", "9FFF", "Beta Quest", "Mole Hill"]);

    std::fs::remove_dir_all(&folder).unwrap();
}
