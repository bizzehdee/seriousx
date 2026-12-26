//! The recording of the `record` subcommand against a local server and a
//! scripted transport. Every value is made up.

mod support;

use std::{
    cell::RefCell, collections::VecDeque, future::pending, sync::Arc, time::Duration, time::Instant,
};

use serde_json::{Value, json};
use seriousx_app::{
    live_session::{
        Ending, FrameSink, GamepadChannel, LiveError, LiveOptions, Received, Stage, Wants, run_live,
    },
    record::{RecordError, RecordOptions, run_record},
    session::SessionError,
    title_info::TitleInfo,
};
use seriousx_core::{
    Channel, ConnectionFigures, EncodedAudioPacket, EncodedVideoFrame, IceCandidate, Transport,
    TransportError, TransportEvent,
};
use seriousx_input::{
    Button, GamepadChange, GamepadState, KeyChange, KeyboardMouseInput, MouseChange, PadEvent,
    PadInput, PadMap, PadTarget, WindowInput,
};
use seriousx_transport::keyframe_request;
use support::{
    CONSOLES_PATH, ICE_PATH, KEEPALIVE_PATH, PLAY_PATH, SDP_PATH, SERVER_ID, SESSION_PATH,
    assert_no_token, auth::ok, console_body, console_list_body, mount_states, signed_in_client,
    state,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, method, path},
};

const OFFER: &str = "v=0\r\ns=offer\r\n";
const ANSWER: &str = "v=0\r\ns=answer\r\n";
const LOCAL: &str = "candidate:1 1 udp 2113937151 192.0.2.10 50000 typ host";
const REMOTE: &str = "a=candidate:1 1 UDP 100 198.51.100.20 9002 typ host ";
const ACK: &str = r#"{"type":"HandshakeAck","version":"messageV1","id":"x","cv":""}"#;
const FRAME_ONE: [u8; 6] = [0, 0, 0, 1, 0x67, 1];
const FRAME_TWO: [u8; 7] = [0, 0, 0, 1, 0x65, 2, 3];
/// Longer than any test may take: a test that runs to this limit has failed.
const LONG: Duration = Duration::from_secs(30);
const SHORT: Duration = Duration::from_millis(40);

/// A transport that gives the events of a script, and then either closes
/// or stays silent.
struct Scripted {
    events: VecDeque<TransportEvent>,
    closes: bool,
    refuses_candidates: bool,
    answer: Option<String>,
    remote: Vec<IceCandidate>,
    sent: Vec<(Channel, Vec<u8>)>,
    /// The connection figures it reports (#216).
    figures: Option<ConnectionFigures>,
}

impl Scripted {
    fn new(events: Vec<TransportEvent>, closes: bool) -> Self {
        Self {
            events: events.into(),
            closes,
            refuses_candidates: false,
            answer: None,
            remote: Vec::new(),
            sent: Vec::new(),
            figures: None,
        }
    }

    fn sent_on(&self, channel: Channel) -> Vec<&[u8]> {
        self.sent
            .iter()
            .filter(|(sent_on, _)| *sent_on == channel)
            .map(|(_, data)| data.as_slice())
            .collect()
    }
}

impl Transport for Scripted {
    fn create_offer(&mut self) -> Result<String, TransportError> {
        Ok(OFFER.to_owned())
    }

    fn local_candidates(&self) -> Vec<IceCandidate> {
        vec![IceCandidate {
            candidate: LOCAL.to_owned(),
            sdp_mid: Some("0".to_owned()),
            sdp_m_line_index: Some(0),
            username_fragment: Some("abcd".to_owned()),
        }]
    }

    fn accept_answer(&mut self, sdp: &str) -> Result<(), TransportError> {
        self.answer = Some(sdp.to_owned());
        Ok(())
    }

    fn add_remote_candidate(&mut self, candidate: &IceCandidate) -> Result<(), TransportError> {
        if self.refuses_candidates {
            return Err(TransportError::Candidate("refused by the test".to_owned()));
        }
        self.remote.push(candidate.clone());
        Ok(())
    }

    async fn next_event(&mut self) -> Result<TransportEvent, TransportError> {
        match self.events.pop_front() {
            Some(event) => Ok(event),
            None if self.closes => Ok(TransportEvent::Closed),
            None => pending().await,
        }
    }

    fn send(&mut self, channel: Channel, data: &[u8]) -> Result<(), TransportError> {
        self.sent.push((channel, data.to_vec()));
        Ok(())
    }

    fn request_keyframe(&mut self) -> Result<(), TransportError> {
        Ok(())
    }

    fn connection_figures(&self) -> Option<ConnectionFigures> {
        self.figures
    }
}

fn frame(data: &[u8]) -> TransportEvent {
    TransportEvent::VideoFrame(EncodedVideoFrame {
        data: Arc::from(data),
        timestamp: 3000,
        received_at: Instant::now(),
        contiguous: true,
    })
}

/// What a console sends up to its first two frames.
fn stream() -> Vec<TransportEvent> {
    vec![
        TransportEvent::Connected,
        TransportEvent::ChannelOpen(Channel::Chat),
        TransportEvent::ChannelOpen(Channel::Control),
        TransportEvent::ChannelOpen(Channel::Input),
        TransportEvent::ChannelOpen(Channel::Message),
        TransportEvent::ChannelMessage {
            channel: Channel::Message,
            data: ACK.as_bytes().to_vec(),
        },
        frame(&FRAME_ONE),
        frame(&FRAME_TWO),
    ]
}

fn options(duration: Duration, interval: Duration) -> RecordOptions<'static> {
    RecordOptions {
        console: None,
        ask_console: None,
        timeout: Duration::from_secs(5),
        duration,
        keepalive_interval: interval,
        keyframe_interval: interval,
        console_messages: None,
    }
}

fn reply(inner: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({ "exchangeResponse": inner.to_string() }))
}

async fn mount(server: &MockServer, verb: &str, at: &str, response: ResponseTemplate, times: u64) {
    Mock::given(method(verb))
        .and(path(at))
        .respond_with(response)
        .expect(times)
        .mount(server)
        .await;
}

/// Mounts everything up to a ready session, and the stop that must follow.
async fn mount_session(server: &MockServer) {
    let consoles = [console_body("Living room", SERVER_ID)];
    mount(
        server,
        "GET",
        CONSOLES_PATH,
        ok(console_list_body(&consoles, Value::Null)),
        1,
    )
    .await;
    Mock::given(method("POST"))
        .and(path(PLAY_PATH))
        .and(body_partial_json(json!({ "serverId": SERVER_ID })))
        .respond_with(ok(json!({
            "sessionId": "00000000-0000-0000-0000-000000000000",
            "sessionPath": &SESSION_PATH[1..],
            "state": "Provisioning"
        })))
        .expect(1)
        .mount(server)
        .await;
    mount_states(server, &[state("Provisioned")]).await;
    mount(
        server,
        "DELETE",
        SESSION_PATH,
        ResponseTemplate::new(200),
        1,
    )
    .await;
}

/// Mounts the exchange of the SDP and of the candidates.
async fn mount_negotiation(server: &MockServer) {
    Mock::given(method("POST"))
        .and(path(SDP_PATH))
        .and(body_partial_json(
            json!({ "messageType": "offer", "sdp": OFFER }),
        ))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(server)
        .await;
    let answer = reply(json!({ "sdp": ANSWER, "sdpType": "answer" }));
    mount(server, "GET", SDP_PATH, answer, 1).await;
    mount(server, "POST", ICE_PATH, ResponseTemplate::new(200), 1).await;
    let candidates = reply(json!([{ "candidate": REMOTE, "sdpMid": "0", "sdpMLineIndex": 0 }]));
    mount(server, "GET", ICE_PATH, candidates, 1).await;
}

async fn mount_keepalive(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(KEEPALIVE_PATH))
        .respond_with(response)
        .expect(1..)
        .mount(server)
        .await;
}

struct Recorded {
    result: Result<(), RecordError>,
    transport: Scripted,
    frames: Vec<u8>,
    out: String,
}

async fn record(
    server: &MockServer,
    mut transport: Scripted,
    options: &RecordOptions<'_>,
) -> Recorded {
    let (client, _) = signed_in_client(server, 1).await;
    let mut frames = Vec::new();
    let mut out = Vec::new();

    let result = run_record(&client, &mut transport, options, &mut frames, &mut out).await;

    let out = String::from_utf8(out).unwrap();
    assert_no_token(&out);
    for hidden in [OFFER, ANSWER, LOCAL, REMOTE.trim(), "198.51.100.20"] {
        assert!(!out.contains(hidden), "the output holds {hidden}");
    }
    Recorded {
        result,
        transport,
        frames,
        out,
    }
}

#[tokio::test]
async fn the_frames_are_written_in_order_until_the_connection_ends() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;

    let recorded = record(&server, Scripted::new(stream(), true), &options(LONG, LONG)).await;

    recorded.result.unwrap();
    assert_eq!(recorded.frames, [&FRAME_ONE[..], &FRAME_TWO[..]].concat());
    assert_eq!(recorded.transport.answer.as_deref(), Some(ANSWER));
    assert_eq!(recorded.transport.remote.len(), 1);
    assert_eq!(recorded.transport.remote[0].candidate, REMOTE);
    assert_eq!(
        recorded.out,
        "Starting a session on Living room.\n\
         The session is ready. Connecting to the console.\n\
         Connected. Recording for up to 30 seconds.\n\
         The connection to the console ended.\n\
         The session is stopped.\n\
         Frames written: 2 (13 bytes).\n"
    );
}

#[tokio::test]
async fn the_handshake_is_sent_on_the_three_channels() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;

    let recorded = record(&server, Scripted::new(stream(), true), &options(LONG, LONG)).await;

    recorded.result.unwrap();
    assert_eq!(recorded.transport.sent_on(Channel::Message).len(), 7);
    assert_eq!(recorded.transport.sent_on(Channel::Control).len(), 3);
    assert_eq!(recorded.transport.sent_on(Channel::Input).len(), 1);
    assert!(recorded.transport.sent_on(Channel::Chat).is_empty());
}

#[tokio::test]
async fn each_message_of_the_console_on_the_message_channel_is_given_to_the_capture() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let title = br#"{"type":"Message","target":"/streaming/properties/titleinfo","content":"{}"}"#;
    let mut events = stream();
    events.push(TransportEvent::ChannelMessage {
        channel: Channel::Control,
        data: b"not for the capture".to_vec(),
    });
    events.push(TransportEvent::ChannelMessage {
        channel: Channel::Message,
        data: title.to_vec(),
    });
    let captured = RefCell::new(Vec::new());
    let capture = |message: &[u8]| captured.borrow_mut().push(message.to_vec());

    let recorded = record(
        &server,
        Scripted::new(events, true),
        &RecordOptions {
            console_messages: Some(&capture),
            ..options(LONG, LONG)
        },
    )
    .await;

    recorded.result.unwrap();
    assert_eq!(
        *captured.borrow(),
        [ACK.as_bytes().to_vec(), title.to_vec()]
    );
    // The content of a message is in no line of the output.
    assert!(!recorded.out.contains("titleinfo"));
}

#[tokio::test]
async fn the_recording_ends_after_its_time_with_keepalives_and_keyframe_requests() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    mount_keepalive(&server, ResponseTemplate::new(200)).await;

    let recorded = record(
        &server,
        Scripted::new(stream(), false),
        &options(Duration::from_millis(400), SHORT),
    )
    .await;

    recorded.result.unwrap();
    assert_eq!(recorded.frames.len(), 13);
    let keyframe_request = keyframe_request();
    let requests = recorded
        .transport
        .sent_on(Channel::Control)
        .into_iter()
        .filter(|data| *data == keyframe_request.as_slice())
        .count();
    assert!(requests >= 1, "no keyframe request was sent");
    assert!(
        !recorded
            .out
            .contains("The connection to the console ended.")
    );
    assert!(recorded.out.contains("The session is stopped."));
}

#[tokio::test]
async fn no_keyframe_is_requested_before_the_handshake_is_complete() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let events = vec![TransportEvent::Connected, frame(&FRAME_ONE)];

    let recorded = record(
        &server,
        Scripted::new(events, false),
        &RecordOptions {
            keyframe_interval: SHORT,
            ..options(Duration::from_millis(200), LONG)
        },
    )
    .await;

    recorded.result.unwrap();
    assert_eq!(recorded.frames, FRAME_ONE);
    assert!(recorded.transport.sent.is_empty());
}

#[tokio::test]
async fn a_session_that_the_service_ended_ends_the_recording() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let ended = ResponseTemplate::new(404).set_body_json(json!({ "code": "SessionNotFound" }));
    mount_keepalive(&server, ended).await;

    let recorded = record(
        &server,
        Scripted::new(stream(), false),
        &RecordOptions {
            keepalive_interval: SHORT,
            ..options(LONG, LONG)
        },
    )
    .await;

    recorded.result.unwrap();
    assert_eq!(recorded.frames.len(), 13);
    assert!(
        recorded
            .out
            .contains("The streaming service ended the session.")
    );
}

#[tokio::test]
async fn a_connection_without_video_is_an_error_and_the_session_is_stopped() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let events = vec![TransportEvent::Connected];

    let recorded = record(&server, Scripted::new(events, true), &options(LONG, LONG)).await;

    assert!(matches!(recorded.result.unwrap_err(), RecordError::NoVideo));
    assert!(recorded.frames.is_empty());
    assert!(recorded.out.contains("Frames written: 0 (0 bytes)."));
}

#[tokio::test]
async fn a_refused_offer_is_an_error_and_the_session_is_stopped() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount(&server, "POST", SDP_PATH, ResponseTemplate::new(500), 1).await;

    let recorded = record(&server, Scripted::new(stream(), true), &options(LONG, LONG)).await;

    assert!(matches!(
        recorded.result.unwrap_err(),
        RecordError::Signalling(_)
    ));
    assert!(recorded.transport.answer.is_none());
    assert!(recorded.out.ends_with("The session is stopped.\n"));
}

#[tokio::test]
async fn a_console_without_a_usable_candidate_is_an_error() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let mut transport = Scripted::new(stream(), true);
    transport.refuses_candidates = true;

    let recorded = record(&server, transport, &options(LONG, LONG)).await;

    assert!(matches!(
        recorded.result.unwrap_err(),
        RecordError::NoCandidate
    ));
    assert!(recorded.frames.is_empty());
}

#[tokio::test]
async fn an_account_without_a_console_starts_no_session() {
    let server = MockServer::start().await;
    mount(
        &server,
        "GET",
        CONSOLES_PATH,
        ok(console_list_body(&[], Value::Null)),
        1,
    )
    .await;
    mount(&server, "POST", PLAY_PATH, ResponseTemplate::new(500), 0).await;

    let recorded = record(&server, Scripted::new(stream(), true), &options(LONG, LONG)).await;

    assert!(matches!(
        recorded.result.unwrap_err(),
        RecordError::Session(SessionError::NoConsole)
    ));
    assert_eq!(recorded.out, "");
}

/// Keeps each frame, fails on the one numbered `fails_at`, and asks for a
/// keyframe after each frame when `asks` is set.
struct Collecting {
    frames: Vec<Vec<u8>>,
    fails_at: Option<usize>,
    asks: bool,
}

impl FrameSink for Collecting {
    type Error = std::io::Error;

    fn take(&mut self, frame: EncodedVideoFrame) -> Result<Wants, std::io::Error> {
        if self.fails_at == Some(self.frames.len()) {
            return Err(std::io::Error::other("the screen is gone"));
        }
        self.frames.push(frame.data.to_vec());
        Ok(if self.asks {
            Wants::Keyframe
        } else {
            Wants::Nothing
        })
    }
}

fn live_options() -> LiveOptions<'static> {
    LiveOptions {
        console: None,
        ask_console: None,
        cloud_title: None,
        timeout: Duration::from_secs(5),
        keepalive_interval: LONG,
        keyframe_interval: LONG,
        figures_interval: LONG,
        console_messages: None,
        connected_note: "Connected.",
    }
}

#[tokio::test]
async fn a_sink_takes_each_frame_until_the_caller_ends_the_session() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let (client, _) = signed_in_client(&server, 1).await;
    let mut transport = Scripted::new(stream(), false);
    let mut sink = Collecting {
        frames: Vec::new(),
        fails_at: None,
        asks: false,
    };
    let mut out = Vec::new();

    let received = run_live(
        &client,
        &mut transport,
        &live_options(),
        &mut sink,
        None,
        tokio::time::sleep(SHORT),
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(sink.frames, [FRAME_ONE.to_vec(), FRAME_TWO.to_vec()]);
    assert_eq!(received.frames, 2);
    assert_eq!(received.ending, Ending::Stopped);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Starting a session on Living room.\n\
         The session is ready. Connecting to the console.\n\
         Connected.\n\
         The session is stopped.\n"
    );
}

/// An audio packet, as the transport gives it.
fn audio_packet() -> TransportEvent {
    TransportEvent::AudioPacket(EncodedAudioPacket {
        data: Arc::from([0xfc_u8, 0xff, 0xfe].as_slice()),
        timestamp: 960,
        received_at: Instant::now(),
        contiguous: true,
    })
}

#[tokio::test]
async fn the_audio_packets_of_a_session_are_counted() {
    // B15: the log of a silent session says whether its sound arrived.
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let (client, _) = signed_in_client(&server, 1).await;
    let mut events = stream();
    events.extend([audio_packet(), audio_packet()]);
    let mut transport = Scripted::new(events, false);
    let mut sink = Collecting {
        frames: Vec::new(),
        fails_at: None,
        asks: false,
    };

    let received = run_live(
        &client,
        &mut transport,
        &live_options(),
        &mut sink,
        None,
        tokio::time::sleep(SHORT),
        &mut Vec::new(),
    )
    .await
    .unwrap();

    assert_eq!(received.audio_packets, 2);
    assert_eq!(received.frames, 2);
}

/// How a session that `transport` serves ends, with `keepalive`, if any,
/// as the service's answer to a keepalive, and nothing from the caller.
async fn ending_of(transport: Scripted, keepalive: Option<ResponseTemplate>) -> Ending {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    if let Some(keepalive) = keepalive {
        mount_keepalive(&server, keepalive).await;
    }
    let (client, _) = signed_in_client(&server, 1).await;
    let mut transport = transport;
    let mut sink = Collecting {
        frames: Vec::new(),
        fails_at: None,
        asks: false,
    };

    run_live(
        &client,
        &mut transport,
        &LiveOptions {
            keepalive_interval: SHORT,
            ..live_options()
        },
        &mut sink,
        None,
        std::future::pending(),
        &mut Vec::new(),
    )
    .await
    .unwrap()
    .ending
}

/// A sink that notes the console chosen, the stages of the session start,
/// the titles and the connection figures.
#[derive(Default)]
struct Staged {
    /// The server IDs given, with how many stages had come before each.
    consoles: Vec<(String, usize)>,
    stages: Vec<Stage>,
    titles: Vec<TitleInfo>,
    figures: Vec<ConnectionFigures>,
}

impl FrameSink for Staged {
    type Error = std::io::Error;

    fn take(&mut self, _: EncodedVideoFrame) -> Result<Wants, std::io::Error> {
        Ok(Wants::Nothing)
    }

    fn console(&mut self, server_id: &str) {
        self.consoles
            .push((server_id.to_owned(), self.stages.len()));
    }

    fn stage(&mut self, stage: Stage) {
        self.stages.push(stage);
    }

    fn title(&mut self, title: TitleInfo) {
        self.titles.push(title);
    }

    fn connection(&mut self, figures: ConnectionFigures) {
        self.figures.push(figures);
    }
}

#[tokio::test]
async fn a_sink_gets_the_transports_connection_figures_once_connected() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let (client, _) = signed_in_client(&server, 1).await;
    let figures = ConnectionFigures {
        loss: Some(0.06),
        round_trip: None,
    };
    let mut transport = Scripted::new(stream(), false);
    transport.figures = Some(figures);
    let mut sink = Staged::default();

    run_live(
        &client,
        &mut transport,
        &LiveOptions {
            figures_interval: SHORT,
            ..live_options()
        },
        &mut sink,
        None,
        tokio::time::sleep(SHORT * 4),
        &mut Vec::new(),
    )
    .await
    .unwrap();

    assert!(!sink.figures.is_empty(), "no figures reached the sink");
    assert!(sink.figures.iter().all(|given| *given == figures));
}

#[tokio::test]
async fn a_sink_is_told_of_each_title_that_the_console_names() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let (client, _) = signed_in_client(&server, 1).await;
    let content = json!({ "titleaumid": "Contoso.Game_8wekyb3d8bbwe!App", "titleid": "66591171" });
    let mut events = stream();
    events.insert(
        6,
        TransportEvent::ChannelMessage {
            channel: Channel::Message,
            data: json!({
                "content": content.to_string(),
                "target": "/streaming/properties/titleinfo",
                "type": "Message"
            })
            .to_string()
            .into_bytes(),
        },
    );
    let mut transport = Scripted::new(events, true);
    let mut sink = Staged::default();

    run_live(
        &client,
        &mut transport,
        &live_options(),
        &mut sink,
        None,
        std::future::pending(),
        &mut Vec::new(),
    )
    .await
    .unwrap();

    assert_eq!(
        sink.titles,
        [TitleInfo {
            id: "66591171".to_owned(),
            package: Some("Contoso.Game_8wekyb3d8bbwe".to_owned()),
        }]
    );
}

#[tokio::test]
async fn a_sink_is_told_the_console_then_each_stage_of_the_start_in_order() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let (client, _) = signed_in_client(&server, 1).await;
    let mut transport = Scripted::new(stream(), true);
    let mut sink = Staged::default();

    run_live(
        &client,
        &mut transport,
        &live_options(),
        &mut sink,
        None,
        std::future::pending(),
        &mut Vec::new(),
    )
    .await
    .unwrap();

    assert_eq!(
        sink.stages,
        [Stage::Starting, Stage::Connecting, Stage::Connected]
    );
    assert_eq!(sink.consoles, [(SERVER_ID.to_owned(), 0)]);
}

#[tokio::test]
async fn a_session_whose_connection_closes_ends_as_lost() {
    let ending = ending_of(Scripted::new(stream(), true), None).await;

    assert_eq!(ending, Ending::ConnectionLost);
}

#[tokio::test]
async fn a_session_that_the_service_ends_ends_by_the_service() {
    let ended = ResponseTemplate::new(404).set_body_json(json!({ "code": "SessionNotFound" }));

    let ending = ending_of(Scripted::new(stream(), false), Some(ended)).await;

    assert_eq!(ending, Ending::ByService);
}

#[tokio::test]
async fn a_sink_that_fails_ends_the_session_and_the_session_is_stopped() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let (client, _) = signed_in_client(&server, 1).await;
    let mut transport = Scripted::new(stream(), false);
    let mut sink = Collecting {
        frames: Vec::new(),
        fails_at: Some(0),
        asks: false,
    };
    let mut out = Vec::new();

    let result = run_live(
        &client,
        &mut transport,
        &live_options(),
        &mut sink,
        None,
        tokio::time::sleep(LONG),
        &mut out,
    )
    .await;

    assert!(matches!(result, Err(LiveError::Frames(_))));
    assert!(
        String::from_utf8(out)
            .unwrap()
            .ends_with("The session is stopped.\n")
    );
}

/// Runs a session whose sink asks for a keyframe after each frame, until a
/// short time has passed, and gives the transport back.
async fn session_that_asks(events: Vec<TransportEvent>) -> Scripted {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let (client, _) = signed_in_client(&server, 1).await;
    let mut transport = Scripted::new(events, false);
    let mut sink = Collecting {
        frames: Vec::new(),
        fails_at: None,
        asks: true,
    };

    run_live(
        &client,
        &mut transport,
        &live_options(),
        &mut sink,
        None,
        tokio::time::sleep(SHORT),
        &mut Vec::new(),
    )
    .await
    .unwrap();
    transport
}

#[tokio::test]
async fn a_keyframe_that_a_sink_asks_for_is_requested_at_once_and_once_in_a_short_time() {
    // Both frames arrive within the shortest gap between two requests, and
    // the periodic request is far away.
    let transport = session_that_asks(stream()).await;

    let control = transport.sent_on(Channel::Control);
    let requests = control
        .iter()
        .filter(|message| **message == keyframe_request())
        .count();
    assert_eq!(requests, 1);
}

#[tokio::test]
async fn no_keyframe_is_asked_for_before_the_handshake_is_complete() {
    let transport = session_that_asks(vec![TransportEvent::Connected, frame(&FRAME_ONE)]).await;

    assert!(transport.sent_on(Channel::Control).is_empty());
}

/// A sink that decodes apart from `take`, as the decode thread does
/// (T155): each frame's outcome comes back through `decoded`, and is the
/// given one.
struct DecodingApart {
    outcome: fn() -> Result<Wants, std::io::Error>,
    sender: tokio::sync::mpsc::UnboundedSender<Result<Wants, std::io::Error>>,
    outcomes: tokio::sync::mpsc::UnboundedReceiver<Result<Wants, std::io::Error>>,
}

impl DecodingApart {
    fn new(outcome: fn() -> Result<Wants, std::io::Error>) -> Self {
        let (sender, outcomes) = tokio::sync::mpsc::unbounded_channel();
        Self {
            outcome,
            sender,
            outcomes,
        }
    }
}

impl FrameSink for DecodingApart {
    type Error = std::io::Error;

    fn take(&mut self, _: EncodedVideoFrame) -> Result<Wants, std::io::Error> {
        self.sender.send((self.outcome)()).unwrap();
        Ok(Wants::Nothing)
    }

    async fn decoded(&mut self) -> Result<Wants, std::io::Error> {
        match self.outcomes.recv().await {
            Some(outcome) => outcome,
            None => std::future::pending().await,
        }
    }
}

/// Runs a session whose sink decodes apart, each frame giving `outcome`,
/// until a short time has passed.
async fn session_decoding_apart(
    outcome: fn() -> Result<Wants, std::io::Error>,
) -> (Scripted, Result<Received, LiveError<std::io::Error>>) {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let (client, _) = signed_in_client(&server, 1).await;
    let mut transport = Scripted::new(stream(), false);
    let mut sink = DecodingApart::new(outcome);

    let result = run_live(
        &client,
        &mut transport,
        &live_options(),
        &mut sink,
        None,
        tokio::time::sleep(SHORT),
        &mut Vec::new(),
    )
    .await;
    (transport, result)
}

#[tokio::test]
async fn a_keyframe_wanted_after_a_decode_apart_is_requested() {
    let (transport, result) = session_decoding_apart(|| Ok(Wants::Keyframe)).await;

    result.unwrap();
    let requests = transport
        .sent_on(Channel::Control)
        .iter()
        .filter(|message| **message == keyframe_request())
        .count();
    assert_eq!(requests, 1);
}

#[tokio::test]
async fn a_failure_of_a_decode_apart_ends_the_session() {
    let (_, result) =
        session_decoding_apart(|| Err(std::io::Error::other("the decoder failed"))).await;

    assert!(matches!(result, Err(LiveError::Frames(_))));
}

/// Runs a session that feeds `changes` of a gamepad, until a short time
/// has passed, and gives the transport back.
async fn session_with_gamepad(changes: Vec<GamepadChange>) -> Scripted {
    session_with_input(changes, None, None).await
}

/// Runs a session that feeds `changes` of a gamepad and, when given,
/// `keyboard_mouse` changes of the window, with `virtual_pad` when it is
/// the input device, until a short time has passed, and gives the transport
/// back.
async fn session_with_input(
    changes: Vec<GamepadChange>,
    keyboard_mouse: Option<Vec<WindowInput>>,
    virtual_pad: Option<PadMap>,
) -> Scripted {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let (client, _) = signed_in_client(&server, 1).await;
    let mut transport = Scripted::new(stream(), false);
    let mut sink = Collecting {
        frames: Vec::new(),
        fails_at: None,
        asks: false,
    };
    let (sender, changes_receiver) = tokio::sync::mpsc::unbounded_channel();
    for change in changes {
        sender.send(change).unwrap();
    }
    let (rumble, _rumbles) = std::sync::mpsc::channel();
    let mut channel = GamepadChannel {
        changes: changes_receiver,
        rumble,
        keyboard_mouse: keyboard_mouse.map(|inputs| {
            let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
            for input in inputs {
                sender.send(input).unwrap();
            }
            receiver
        }),
        virtual_pad,
        pad_maps: None,
        input_delay: None,
    };

    run_live(
        &client,
        &mut transport,
        &live_options(),
        &mut sink,
        Some(&mut channel),
        tokio::time::sleep(SHORT),
        &mut Vec::new(),
    )
    .await
    .unwrap();
    transport
}

#[tokio::test]
async fn a_gamepad_is_announced_and_its_state_sent_once_the_handshake_is_complete() {
    let mut pressed = GamepadState::default();
    pressed.press(Button::A, true);

    let transport = session_with_gamepad(vec![
        GamepadChange::Connected,
        GamepadChange::State(pressed),
    ])
    .await;

    let control = transport.sent_on(Channel::Control);
    let announced = br#"{"message":"gamepadChanged","gamepadIndex":0,"wasAdded":true}"#;
    // The handshake announces the gamepad and withdraws it; then it is
    // announced again, for good.
    assert_eq!(control.len(), 4, "{control:?}");
    assert_eq!(control[3], announced.to_vec());
    let reports: Vec<_> = transport
        .sent_on(Channel::Input)
        .into_iter()
        .filter(|packet| packet[0..2] == [2, 0])
        .collect();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0][16..18], (Button::A as u16).to_le_bytes());
}

/// A keepalive that the service does not answer must hold back neither the
/// controller nor the end of the session (#225).
#[tokio::test]
async fn a_slow_keepalive_holds_back_neither_the_gamepad_nor_the_end() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    mount_keepalive(&server, ResponseTemplate::new(200).set_delay(LONG)).await;
    let (client, _) = signed_in_client(&server, 1).await;
    let mut transport = Scripted::new(stream(), false);
    let mut sink = Collecting {
        frames: Vec::new(),
        fails_at: None,
        asks: false,
    };
    let (sender, changes) = tokio::sync::mpsc::unbounded_channel();
    let (rumble, _rumbles) = std::sync::mpsc::channel();
    let mut channel = GamepadChannel {
        changes,
        rumble,
        keyboard_mouse: None,
        virtual_pad: None,
        pad_maps: None,
        input_delay: None,
    };
    // The press comes once the keepalive is under way, then the end.
    let until = async {
        while !server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .any(|request| request.url.path() == KEEPALIVE_PATH)
        {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let mut pressed = GamepadState::default();
        pressed.press(Button::A, true);
        sender.send(GamepadChange::Connected).unwrap();
        sender.send(GamepadChange::State(pressed)).unwrap();
        tokio::time::sleep(SHORT).await;
    };
    // The waiting itself runs apart, so that it goes on whatever the
    // session's loop serves.
    let (end, ended) = tokio::sync::oneshot::channel();

    let options = LiveOptions {
        keepalive_interval: SHORT,
        ..live_options()
    };
    let mut out = Vec::new();
    let session = run_live(
        &client,
        &mut transport,
        &options,
        &mut sink,
        Some(&mut channel),
        async {
            let _ = ended.await;
        },
        &mut out,
    );
    let (received, ()) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(session, async {
            until.await;
            let _ = end.send(());
        })
    })
    .await
    .expect("the session ends while the keepalive is unanswered");

    assert_eq!(received.unwrap().ending, Ending::Stopped);
    let reports = transport
        .sent_on(Channel::Input)
        .into_iter()
        .filter(|packet| packet[0..2] == [2, 0])
        .count();
    assert_eq!(reports, 1);
}

#[tokio::test]
async fn keyboard_and_mouse_are_attached_at_index_1_and_their_changes_sent() {
    let transport = session_with_input(
        Vec::new(),
        Some(vec![
            WindowInput::KeyboardMouse(KeyboardMouseInput::Key(KeyChange {
                code: 0x0D,
                pressed: true,
            })),
            WindowInput::KeyboardMouse(KeyboardMouseInput::Mouse(MouseChange {
                dx: 4,
                dy: 0,
                buttons: 0,
            })),
        ]),
        None,
    )
    .await;

    let control = transport.sent_on(Channel::Control);
    let attached = br#"{"message":"gamepadChanged","gamepadIndex":1,"wasAdded":true}"#;
    assert_eq!(control.last().unwrap(), &attached.to_vec(), "{control:?}");
    let input = transport.sent_on(Channel::Input);
    let keyboard: Vec<_> = input.iter().filter(|p| p[0..2] == [64, 0]).collect();
    let mouse: Vec<_> = input.iter().filter(|p| p[0..2] == [32, 0]).collect();
    assert_eq!(keyboard.len(), 1);
    assert_eq!(keyboard[0][14..18], [1, 2, 1, 0x0D], "one press of Enter");
    assert_eq!(mouse.len(), 1);
    assert_eq!(mouse[0][15..19], 4i32.to_le_bytes());
}

#[tokio::test]
async fn the_virtual_pads_keys_are_sent_as_the_gamepad_at_index_0() {
    let transport = session_with_input(
        Vec::new(),
        Some(vec![WindowInput::Pad(PadEvent::Input(
            PadInput::key("Space"),
            true,
        ))]),
        Some(PadMap::default()),
    )
    .await;

    let control = transport.sent_on(Channel::Control);
    let announced = br#"{"message":"gamepadChanged","gamepadIndex":0,"wasAdded":true}"#;
    assert_eq!(control.last().unwrap(), &announced.to_vec(), "{control:?}");
    let input = transport.sent_on(Channel::Input);
    let reports: Vec<_> = input.iter().filter(|p| p[0..2] == [2, 0]).collect();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0][15], 0, "index 0");
    assert_eq!(reports[0][16..18], (Button::A as u16).to_le_bytes());
    assert!(
        !input.iter().any(|p| p[0..2] == [64, 0]),
        "no keyboard frame"
    );
}

#[tokio::test]
async fn a_new_mapping_of_the_virtual_pad_applies_mid_session() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let (client, _) = signed_in_client(&server, 1).await;
    let mut transport = Scripted::new(stream(), false);
    let mut sink = Staged::default();
    let (_changes, changes_receiver) = tokio::sync::mpsc::unbounded_channel();
    let (rumble, _rumbles) = std::sync::mpsc::channel();
    let (keys, keys_receiver) = tokio::sync::mpsc::unbounded_channel();
    let (maps, maps_receiver) = tokio::sync::mpsc::unbounded_channel();
    let mut swapped = PadMap::default();
    swapped.set(PadInput::key("Space"), PadTarget::Button(Button::B));
    maps.send(swapped).unwrap();
    // `until` first runs once the session streams, however long its start
    // took, so the key always comes after the session has the mapping.
    let until = async move {
        tokio::time::sleep(SHORT / 4).await;
        let _ = keys.send(WindowInput::Pad(PadEvent::Input(
            PadInput::key("Space"),
            true,
        )));
        tokio::time::sleep(SHORT / 4).await;
    };
    let mut channel = GamepadChannel {
        changes: changes_receiver,
        rumble,
        keyboard_mouse: Some(keys_receiver),
        virtual_pad: Some(PadMap::default()),
        pad_maps: Some(maps_receiver),
        input_delay: None,
    };

    run_live(
        &client,
        &mut transport,
        &live_options(),
        &mut sink,
        Some(&mut channel),
        until,
        &mut Vec::new(),
    )
    .await
    .unwrap();

    let input = transport.sent_on(Channel::Input);
    let reports: Vec<_> = input.iter().filter(|p| p[0..2] == [2, 0]).collect();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert_eq!(reports[0][16..18], (Button::B as u16).to_le_bytes());
}

#[tokio::test]
async fn a_gamepad_that_goes_is_withdrawn() {
    let transport = session_with_gamepad(vec![
        GamepadChange::State(GamepadState::default()),
        GamepadChange::Disconnected,
    ])
    .await;

    let control = transport.sent_on(Channel::Control);
    let withdrawn = br#"{"message":"gamepadChanged","gamepadIndex":0,"wasAdded":false}"#;
    assert_eq!(control.last().unwrap(), &withdrawn.to_vec(), "{control:?}");
}

#[tokio::test]
async fn the_consoles_rumble_reaches_the_gamepad_reader() {
    let server = MockServer::start().await;
    mount_session(&server).await;
    mount_negotiation(&server).await;
    let (client, _) = signed_in_client(&server, 1).await;
    let mut vibration = vec![128, 0, 0, 0, 100, 50, 0, 0];
    vibration.extend_from_slice(&200u16.to_le_bytes());
    vibration.extend_from_slice(&0u16.to_le_bytes());
    vibration.push(0);
    let mut events = stream();
    events.push(TransportEvent::ChannelMessage {
        channel: Channel::Input,
        data: vibration,
    });
    let mut transport = Scripted::new(events, false);
    let mut sink = Collecting {
        frames: Vec::new(),
        fails_at: None,
        asks: false,
    };
    let (_changes, changes_receiver) = tokio::sync::mpsc::unbounded_channel();
    let (rumble, rumbles) = std::sync::mpsc::channel();
    let mut channel = GamepadChannel {
        changes: changes_receiver,
        rumble,
        keyboard_mouse: None,
        virtual_pad: None,
        pad_maps: None,
        input_delay: None,
    };

    run_live(
        &client,
        &mut transport,
        &live_options(),
        &mut sink,
        Some(&mut channel),
        tokio::time::sleep(SHORT),
        &mut Vec::new(),
    )
    .await
    .unwrap();

    let played = rumbles.try_recv().expect("a rumble was handed on");
    assert_eq!((played.left_motor, played.right_motor), (1.0, 0.5));
    assert_eq!(played.duration, Duration::from_millis(200));
}
