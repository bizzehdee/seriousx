//! The session of the `session` subcommand against a local server. Every
//! value is made up.

mod support;

use std::time::Duration;

use serde_json::{Value, json};
use seriousx_app::session::{AskConsole, ConsoleAnswer, SessionError, run_session};
use seriousx_signalling::SignallingError;
use support::{
    CONSOLES_PATH, PLAY_PATH, SERVER_ID, SESSION_PATH, STATE_PATH, TestTime, assert_no_token,
    auth::ok, console_body, console_list_body, mount_states, signed_in_client, state,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, method, path},
};

const TIMEOUT: Duration = Duration::from_secs(60);
const OTHER_SERVER_ID: &str = "F000000000000002";

async fn mount_consoles(server: &MockServer, consoles: &[Value]) {
    Mock::given(method("GET"))
        .and(path(CONSOLES_PATH))
        .respond_with(ok(console_list_body(consoles, Value::Null)))
        .expect(1)
        .mount(server)
        .await;
}

/// Mounts the session start for the console `server_id`, and requires
/// `times` requests.
async fn mount_play(server: &MockServer, server_id: &str, times: u64) {
    Mock::given(method("POST"))
        .and(path(PLAY_PATH))
        .and(body_partial_json(json!({ "serverId": server_id })))
        .respond_with(ok(json!({
            "sessionId": "00000000-0000-0000-0000-000000000000",
            "sessionPath": &SESSION_PATH[1..],
            "state": "Provisioning"
        })))
        .expect(times)
        .mount(server)
        .await;
}

async fn mount_stop(server: &MockServer, status: u16, times: u64) {
    Mock::given(method("DELETE"))
        .and(path(SESSION_PATH))
        .respond_with(ResponseTemplate::new(status))
        .expect(times)
        .mount(server)
        .await;
}

/// Runs the subcommand against `server` and returns the result and the
/// output.
async fn run(
    server: &MockServer,
    wanted: Option<&str>,
    timeout: Duration,
) -> (Result<(), SessionError>, String) {
    run_with(server, wanted, None, timeout).await
}

/// As `run`, with `ask` to choose among several consoles.
async fn run_with(
    server: &MockServer,
    wanted: Option<&str>,
    ask: Option<AskConsole<'_>>,
    timeout: Duration,
) -> (Result<(), SessionError>, String) {
    let (client, _) = signed_in_client(server, 1).await;
    let time = TestTime::new();
    let mut out = Vec::new();

    let result = run_session(
        &client,
        wanted,
        ask,
        timeout,
        |duration| time.sleep(duration),
        || time.now(),
        &mut out,
    )
    .await;

    (result, String::from_utf8(out).unwrap())
}

/// Runs the subcommand on an account with `consoles`, where no session
/// may start.
async fn run_without_a_session(consoles: &[Value], wanted: Option<&str>) -> (SessionError, String) {
    let server = MockServer::start().await;
    mount_consoles(&server, consoles).await;
    Mock::given(method("POST"))
        .and(path(PLAY_PATH))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;

    let (result, out) = run(&server, wanted, TIMEOUT).await;

    (result.unwrap_err(), out)
}

fn two_consoles() -> [Value; 2] {
    [
        console_body("Living room", SERVER_ID),
        console_body("Bedroom", OTHER_SERVER_ID),
    ]
}

#[tokio::test]
async fn a_ready_session_is_reported_with_its_time_and_is_stopped() {
    let server = MockServer::start().await;
    mount_consoles(&server, &[console_body("Living room", SERVER_ID)]).await;
    mount_play(&server, SERVER_ID, 1).await;
    mount_states(
        &server,
        &[
            state("Provisioning"),
            state("Provisioning"),
            state("Provisioning"),
            state("Provisioned"),
        ],
    )
    .await;
    mount_stop(&server, 200, 1).await;

    let (result, out) = run(&server, None, TIMEOUT).await;

    result.unwrap();
    assert_eq!(
        out,
        "Starting a session on Living room.\n\
         Waiting up to 60 seconds for the session to be ready.\n\
         The session was ready after 1.5 seconds.\n\
         The session is stopped.\n"
    );
    assert_no_token(&out);
}

#[tokio::test]
async fn a_console_is_chosen_by_its_name() {
    let server = MockServer::start().await;
    mount_consoles(&server, &two_consoles()).await;
    mount_play(&server, OTHER_SERVER_ID, 1).await;
    mount_states(&server, &[state("Provisioned")]).await;
    mount_stop(&server, 200, 1).await;

    let (result, out) = run(&server, Some("Bedroom"), TIMEOUT).await;

    result.unwrap();
    assert!(out.starts_with("Starting a session on Bedroom.\n"), "{out}");
}

#[tokio::test]
async fn a_console_is_chosen_by_its_server_id() {
    let server = MockServer::start().await;
    mount_consoles(&server, &two_consoles()).await;
    mount_play(&server, OTHER_SERVER_ID, 1).await;
    mount_states(&server, &[state("Provisioned")]).await;
    mount_stop(&server, 200, 1).await;

    let (result, out) = run(&server, Some(OTHER_SERVER_ID), TIMEOUT).await;

    result.unwrap();
    assert!(out.starts_with("Starting a session on Bedroom.\n"), "{out}");
}

#[tokio::test]
async fn a_server_id_wins_over_a_console_with_that_name() {
    let consoles = [
        console_body(OTHER_SERVER_ID, SERVER_ID),
        console_body("Bedroom", OTHER_SERVER_ID),
    ];
    let server = MockServer::start().await;
    mount_consoles(&server, &consoles).await;
    mount_play(&server, OTHER_SERVER_ID, 1).await;
    mount_states(&server, &[state("Provisioned")]).await;
    mount_stop(&server, 200, 1).await;

    let (result, _) = run(&server, Some(OTHER_SERVER_ID), TIMEOUT).await;

    result.unwrap();
}

#[tokio::test]
async fn an_account_without_a_console_starts_no_session() {
    let (error, out) = run_without_a_session(&[], None).await;

    assert!(matches!(error, SessionError::NoConsole), "{error:?}");
    assert_eq!(out, "");
}

#[tokio::test]
async fn several_consoles_need_a_choice() {
    let (error, out) = run_without_a_session(&two_consoles(), None).await;

    assert!(
        matches!(error, SessionError::SeveralConsoles { count: 2 }),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "the account has 2 consoles; name one with --console (see `seriousx consoles`)"
    );
    assert_eq!(out, "");
}

#[tokio::test]
async fn a_name_that_no_console_has_starts_no_session() {
    let (error, _) = run_without_a_session(&two_consoles(), Some("Kitchen")).await;

    assert!(matches!(error, SessionError::ConsoleNotFound), "{error:?}");
}

#[tokio::test]
async fn a_name_that_two_consoles_have_needs_the_server_id() {
    let consoles = [
        console_body("Xbox", SERVER_ID),
        console_body("Xbox", OTHER_SERVER_ID),
    ];

    let (error, _) = run_without_a_session(&consoles, Some("Xbox")).await;

    assert!(
        matches!(error, SessionError::AmbiguousName { count: 2 }),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_failed_session_is_an_error_and_is_stopped() {
    let server = MockServer::start().await;
    mount_consoles(&server, &[console_body("Living room", SERVER_ID)]).await;
    mount_play(&server, SERVER_ID, 1).await;
    let failed = json!({
        "state": "Failed",
        "errorDetails": { "code": "ConsoleBusy", "message": "The console is in use." }
    });
    mount_states(&server, &[state("Provisioning"), failed]).await;
    mount_stop(&server, 200, 1).await;

    let (result, out) = run(&server, None, TIMEOUT).await;

    let error = result.unwrap_err();
    assert!(
        matches!(
            error,
            SessionError::NotReady(SignallingError::SessionFailed { .. })
        ),
        "{error:?}"
    );
    assert_eq!(
        out,
        "Starting a session on Living room.\n\
         Waiting up to 60 seconds for the session to be ready.\n\
         The session is stopped.\n"
    );
}

#[tokio::test]
async fn a_session_over_the_time_limit_is_an_error_and_is_stopped() {
    let server = MockServer::start().await;
    mount_consoles(&server, &[console_body("Living room", SERVER_ID)]).await;
    mount_play(&server, SERVER_ID, 1).await;
    Mock::given(method("GET"))
        .and(path(STATE_PATH))
        .respond_with(ok(state("Provisioning")))
        .expect(3)
        .mount(&server)
        .await;
    mount_stop(&server, 200, 1).await;

    let (result, out) = run(&server, None, Duration::from_secs(1)).await;

    let error = result.unwrap_err();
    assert!(
        matches!(
            error,
            SessionError::NotReady(SignallingError::SessionTimedOut { .. })
        ),
        "{error:?}"
    );
    assert!(
        out.contains("Waiting up to 1 seconds for the session to be ready.\n"),
        "{out}"
    );
    assert!(out.ends_with("The session is stopped.\n"), "{out}");
}

#[tokio::test]
async fn a_session_that_cannot_start_is_an_error() {
    let server = MockServer::start().await;
    mount_consoles(&server, &[console_body("Living room", SERVER_ID)]).await;
    Mock::given(method("POST"))
        .and(path(PLAY_PATH))
        .respond_with(ResponseTemplate::new(500))
        .expect(1)
        .mount(&server)
        .await;
    mount_stop(&server, 200, 0).await;

    let (result, out) = run(&server, None, TIMEOUT).await;

    let error = result.unwrap_err();
    assert!(matches!(error, SessionError::Start(_)), "{error:?}");
    assert_eq!(out, "Starting a session on Living room.\n");
}

#[tokio::test]
async fn a_ready_session_that_cannot_be_stopped_is_an_error() {
    let server = MockServer::start().await;
    mount_consoles(&server, &[console_body("Living room", SERVER_ID)]).await;
    mount_play(&server, SERVER_ID, 1).await;
    mount_states(&server, &[state("Provisioned")]).await;
    mount_stop(&server, 500, 1).await;

    let (result, out) = run(&server, None, TIMEOUT).await;

    let error = result.unwrap_err();
    assert!(matches!(error, SessionError::Stop(_)), "{error:?}");
    assert!(
        out.ends_with(
            "The session was ready after 0.0 seconds.\nThe session could not be stopped.\n"
        ),
        "{out}"
    );
}

#[tokio::test]
async fn a_session_that_is_not_ready_and_cannot_be_stopped_reports_the_first_failure() {
    let server = MockServer::start().await;
    mount_consoles(&server, &[console_body("Living room", SERVER_ID)]).await;
    mount_play(&server, SERVER_ID, 1).await;
    mount_states(&server, &[state("Failed")]).await;
    mount_stop(&server, 500, 1).await;

    let (result, out) = run(&server, None, TIMEOUT).await;

    let error = result.unwrap_err();
    assert!(matches!(error, SessionError::NotReady(_)), "{error:?}");
    assert!(
        out.ends_with("The session could not be stopped.\n"),
        "{out}"
    );
}

#[tokio::test]
async fn several_consoles_with_an_answer_start_a_session_on_the_chosen_one() {
    let server = MockServer::start().await;
    mount_consoles(&server, &two_consoles()).await;
    mount_play(&server, OTHER_SERVER_ID, 1).await;
    mount_states(&server, &[state("Provisioned")]).await;
    mount_stop(&server, 200, 1).await;
    let offered = std::cell::Cell::new(0);
    let ask = |consoles: &[seriousx_signalling::Console]| {
        offered.set(consoles.len());
        ConsoleAnswer::Chosen(1)
    };

    let (result, out) = run_with(&server, None, Some(&ask), TIMEOUT).await;

    result.unwrap();
    assert_eq!(offered.get(), 2);
    assert!(out.starts_with("Starting a session on Bedroom.\n"), "{out}");
}

#[tokio::test]
async fn several_consoles_without_an_answer_start_no_session() {
    let server = MockServer::start().await;
    mount_consoles(&server, &two_consoles()).await;
    Mock::given(method("POST"))
        .and(path(PLAY_PATH))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;
    let no_answer = |_: &[seriousx_signalling::Console]| ConsoleAnswer::NoAnswer;

    let (result, out) = run_with(&server, None, Some(&no_answer), TIMEOUT).await;

    let error = result.unwrap_err();
    assert!(matches!(error, SessionError::NoChoice), "{error:?}");
    assert_eq!(error.to_string(), "no console was chosen");
    assert_eq!(out, "");
}

#[tokio::test]
async fn several_consoles_where_no_one_can_be_asked_need_a_console_name() {
    let server = MockServer::start().await;
    mount_consoles(&server, &two_consoles()).await;
    Mock::given(method("POST"))
        .and(path(PLAY_PATH))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;
    let cannot_ask = |_: &[seriousx_signalling::Console]| ConsoleAnswer::CannotAsk;

    let (result, out) = run_with(&server, None, Some(&cannot_ask), TIMEOUT).await;

    let error = result.unwrap_err();
    assert!(
        matches!(error, SessionError::SeveralConsoles { count: 2 }),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "the account has 2 consoles; name one with --console (see `seriousx consoles`)"
    );
    assert_eq!(out, "");
}

#[tokio::test]
async fn one_console_or_a_named_one_is_taken_without_asking() {
    let never = |_: &[seriousx_signalling::Console]| -> ConsoleAnswer {
        panic!("the user was asked although no choice was needed")
    };
    let one = MockServer::start().await;
    mount_consoles(&one, &[console_body("Living room", SERVER_ID)]).await;
    mount_play(&one, SERVER_ID, 1).await;
    mount_states(&one, &[state("Provisioned")]).await;
    mount_stop(&one, 200, 1).await;
    let named = MockServer::start().await;
    mount_consoles(&named, &two_consoles()).await;
    mount_play(&named, OTHER_SERVER_ID, 1).await;
    mount_states(&named, &[state("Provisioned")]).await;
    mount_stop(&named, 200, 1).await;

    run_with(&one, None, Some(&never), TIMEOUT).await.0.unwrap();
    run_with(&named, Some(OTHER_SERVER_ID), Some(&never), TIMEOUT)
        .await
        .0
        .unwrap();
}
