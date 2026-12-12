//! The transport against a second `str0m` peer on the loopback interface.
//!
//! The peer stands in for the console: it answers the offer, opens no
//! channel of its own, sends H.264 frames and echoes what it is told. The
//! test shows that the client's offer, loop and channels work with another
//! WebRTC peer. It does not show that they work with a console.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    time::{Duration, Instant},
};

use seriousx_core::{
    Channel, EncodedAudioPacket, EncodedVideoFrame, IceCandidate, Transport, TransportEvent,
};
use seriousx_transport::{ReceiveBuffer, WebRtcTransport};
use str0m::{
    Candidate, Event, Input, Output, Rtc,
    change::SdpOffer,
    channel::ChannelId,
    format::Codec,
    media::{Frequency, MediaKind, MediaTime, Mid},
    net::{Protocol, Receive},
};
use tokio::net::UdpSocket;

const LOOPBACK: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
const FRAME_INTERVAL: Duration = Duration::from_millis(20);
const FIRST_TIMESTAMP: u64 = 90_000;
const TIMESTAMP_STEP: u64 = 3_000;
const GREETING: &[u8] = b"hello from the console";
const PING: &[u8] = b"ping";

/// One access unit in Annex B form: a parameter set, a picture parameter
/// set and a slice that is larger than one packet. The bytes are not a
/// picture; only their framing matters here.
fn frame() -> Vec<u8> {
    let mut frame = Vec::new();
    for nal in [
        vec![0x67, 0x42, 0xe0, 0x1f, 0x8c, 0x8d, 0x40],
        vec![0x68, 0xce, 0x3c, 0x80],
        std::iter::once(0x65)
            .chain((0..4000u32).map(|index| (index % 251) as u8 + 1))
            .collect(),
    ] {
        frame.extend_from_slice(&[0, 0, 0, 1]);
        frame.extend_from_slice(&nal);
    }
    frame
}

/// A made-up Opus packet: the transport does not read its content.
const AUDIO_PACKET: &[u8] = &[0xfc, 0xff, 0xfe, 1, 2, 3, 4, 5];
/// The first RTP time of the audio, on its 48 kHz clock.
const FIRST_AUDIO_TIMESTAMP: u64 = 4800;
/// 20 ms of audio at 48 kHz.
const AUDIO_STEP: u64 = 960;

struct Console {
    rtc: Rtc,
    socket: UdpSocket,
    address: SocketAddr,
    buffer: Vec<u8>,
    video: Option<Mid>,
    audio: Option<Mid>,
    connected: bool,
    /// Label, protocol string and ordering of each channel that opened.
    opened: Vec<(String, String, bool)>,
    labels: HashMap<ChannelId, String>,
    received: Vec<(String, Vec<u8>)>,
    keyframe_requests: usize,
    frames_sent: u64,
    last_frame: Instant,
}

impl Console {
    /// Answers `offer`. Returns the console, its answer and its candidate.
    async fn answering(offer: &str) -> (Self, String, String) {
        let socket = UdpSocket::bind((LOOPBACK, 0)).await.unwrap();
        let address = socket.local_addr().unwrap();
        let mut rtc = Rtc::builder().build(Instant::now());
        let candidate = rtc
            .add_local_candidate(Candidate::host(address, "udp").unwrap())
            .unwrap()
            .to_sdp_string();
        let answer = rtc
            .sdp_api()
            .accept_offer(SdpOffer::from_sdp_string(offer).unwrap())
            .unwrap()
            .to_sdp_string();
        let console = Self {
            rtc,
            socket,
            address,
            buffer: vec![0; 2000],
            video: None,
            audio: None,
            connected: false,
            opened: Vec::new(),
            labels: HashMap::new(),
            received: Vec::new(),
            keyframe_requests: 0,
            frames_sent: 0,
            last_frame: Instant::now(),
        };
        (console, answer, candidate)
    }

    fn add_remote_candidate(&mut self, candidate: &IceCandidate) {
        self.rtc
            .add_remote_candidate(Candidate::from_sdp_string(&candidate.candidate).unwrap());
    }

    /// Sends what is due, then handles one packet or one timeout.
    async fn step(&mut self) {
        if self.connected && self.last_frame.elapsed() >= FRAME_INTERVAL {
            self.send_frame();
        }
        let timeout = loop {
            match self.rtc.poll_output().unwrap() {
                Output::Transmit(transmit) => {
                    let _ = self
                        .socket
                        .try_send_to(&transmit.contents, transmit.destination);
                }
                Output::Event(event) => self.on_event(event),
                Output::Timeout(timeout) => break timeout,
            }
        };
        let wake = timeout.min(Instant::now() + FRAME_INTERVAL);

        tokio::select! {
            received = self.socket.recv_from(&mut self.buffer) => {
                let (length, source) = received.unwrap();
                if let Ok(receive) =
                    Receive::new(Protocol::Udp, source, self.address, &self.buffer[..length])
                {
                    self.rtc
                        .handle_input(Input::Receive(Instant::now(), receive))
                        .unwrap();
                }
            }
            () = tokio::time::sleep_until(wake.into()) => {
                self.rtc.handle_input(Input::Timeout(Instant::now())).unwrap();
            }
        }
    }

    fn on_event(&mut self, event: Event) {
        match event {
            Event::Connected => self.connected = true,
            Event::MediaAdded(media) if media.kind == MediaKind::Video => {
                self.video = Some(media.mid);
            }
            Event::MediaAdded(media) if media.kind == MediaKind::Audio => {
                self.audio = Some(media.mid);
            }
            Event::ChannelOpen(id, label) => {
                let mut channel = self.rtc.channel(id).unwrap();
                let config = channel.config().unwrap().clone();
                if label == "message" {
                    channel.write(true, GREETING).unwrap();
                }
                self.opened
                    .push((label.clone(), config.protocol, config.ordered));
                self.labels.insert(id, label);
            }
            Event::ChannelData(data) => {
                self.received
                    .push((self.labels[&data.id].clone(), data.data));
            }
            Event::KeyframeRequest(_) => self.keyframe_requests += 1,
            _ => {}
        }
    }

    fn send_frame(&mut self) {
        let Some(video) = self.video else { return };
        let writer = self.rtc.writer(video).unwrap();
        let pt = writer
            .payload_params()
            .find(|params| params.spec().codec == Codec::H264)
            .unwrap()
            .pt();
        let time = MediaTime::new(
            FIRST_TIMESTAMP + self.frames_sent * TIMESTAMP_STEP,
            Frequency::NINETY_KHZ,
        );
        writer.write(pt, Instant::now(), time, frame()).unwrap();
        self.send_audio();
        self.frames_sent += 1;
        self.last_frame = Instant::now();
    }

    fn send_audio(&mut self) {
        let Some(audio) = self.audio else { return };
        let writer = self.rtc.writer(audio).unwrap();
        let pt = writer
            .payload_params()
            .find(|params| params.spec().codec == Codec::Opus)
            .unwrap()
            .pt();
        let time = MediaTime::new(
            FIRST_AUDIO_TIMESTAMP + self.frames_sent * AUDIO_STEP,
            Frequency::FORTY_EIGHT_KHZ,
        );
        writer
            .write(pt, Instant::now(), time, AUDIO_PACKET.to_vec())
            .unwrap();
    }
}

#[derive(Default)]
struct Seen {
    connected: bool,
    open: Vec<Channel>,
    messages: Vec<(Channel, Vec<u8>)>,
    frame: Option<EncodedVideoFrame>,
    audio: Option<EncodedAudioPacket>,
}

#[tokio::test]
async fn the_client_connects_opens_its_channels_and_receives_a_frame_and_audio() {
    let started = Instant::now();
    let mut transport = WebRtcTransport::with_local_address(LOOPBACK, ReceiveBuffer::default())
        .await
        .unwrap();
    let offer = transport.create_offer().unwrap();
    let (mut console, answer, console_candidate) = Console::answering(&offer).await;

    let local = transport.local_candidates();
    assert_eq!(local.len(), 1);
    assert_eq!(local[0].sdp_m_line_index, Some(0));
    assert!(local[0].sdp_mid.is_some());
    assert!(local[0].username_fragment.is_some());
    console.add_remote_candidate(&local[0]);

    transport.accept_answer(&answer).unwrap();
    // The reference shows the console's candidates with an attribute
    // prefix and a space at the end.
    transport
        .add_remote_candidate(&IceCandidate {
            candidate: format!("a={console_candidate} "),
            sdp_mid: Some("0".to_owned()),
            sdp_m_line_index: Some(0),
            username_fragment: None,
        })
        .unwrap();

    let mut seen = Seen::default();
    let run = async {
        loop {
            tokio::select! {
                event = transport.next_event() => match event.unwrap() {
                    TransportEvent::Connected => seen.connected = true,
                    TransportEvent::ChannelOpen(channel) => {
                        seen.open.push(channel);
                        if channel == Channel::Input {
                            transport.send(Channel::Input, PING).unwrap();
                        }
                    }
                    TransportEvent::ChannelMessage { channel, data } => {
                        seen.messages.push((channel, data));
                    }
                    TransportEvent::VideoFrame(frame) => {
                        if seen.frame.is_none() {
                            transport.request_keyframe().unwrap();
                            seen.frame = Some(frame);
                        }
                    }
                    TransportEvent::AudioPacket(packet) => {
                        seen.audio.get_or_insert(packet);
                    }
                    TransportEvent::Closed => panic!("the connection closed"),
                },
                () = console.step() => {}
            }
            let client_done = seen.connected
                && seen.open.len() == Channel::ALL.len()
                && !seen.messages.is_empty()
                && seen.frame.is_some()
                && seen.audio.is_some();
            if client_done && !console.received.is_empty() && console.keyframe_requests > 0 {
                break;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(30), run)
        .await
        .expect("the connection completes in time");

    let mut open = seen.open.clone();
    open.sort_by_key(|channel| channel.to_string());
    assert_eq!(open, Channel::ALL);
    assert_eq!(seen.messages, [(Channel::Message, GREETING.to_vec())]);

    let mut opened = console.opened.clone();
    opened.sort();
    assert_eq!(
        opened,
        [
            ("chat".to_owned(), "chatV1".to_owned(), true),
            ("control".to_owned(), "controlV1".to_owned(), true),
            ("input".to_owned(), "1.0".to_owned(), true),
            ("message".to_owned(), "messageV1".to_owned(), true),
        ]
    );
    assert_eq!(console.received, [("input".to_owned(), PING.to_vec())]);

    let received = seen.frame.expect("a frame arrived");
    assert_eq!(&received.data[..], &frame()[..]);
    assert!(received.timestamp >= FIRST_TIMESTAMP);
    assert_eq!((received.timestamp - FIRST_TIMESTAMP) % TIMESTAMP_STEP, 0);
    assert!(received.received_at >= started);
    assert!(received.received_at <= Instant::now());

    let audio = seen.audio.expect("an audio packet arrived");
    assert_eq!(&audio.data[..], AUDIO_PACKET);
    assert!(audio.timestamp >= FIRST_AUDIO_TIMESTAMP);
    assert_eq!((audio.timestamp - FIRST_AUDIO_TIMESTAMP) % AUDIO_STEP, 0);
    assert!(audio.received_at >= started);
}

#[tokio::test]
async fn sending_before_a_channel_is_open_is_an_error() {
    let mut transport = WebRtcTransport::with_local_address(LOOPBACK, ReceiveBuffer::default())
        .await
        .unwrap();
    transport.create_offer().unwrap();

    let error = transport.send(Channel::Control, b"x").unwrap_err();

    assert_eq!(error.to_string(), "the control channel is not open");
}

#[tokio::test]
async fn an_answer_that_is_not_sdp_is_refused() {
    let mut transport = WebRtcTransport::with_local_address(LOOPBACK, ReceiveBuffer::default())
        .await
        .unwrap();
    transport.create_offer().unwrap();

    let error = transport.accept_answer("not sdp").unwrap_err();

    assert!(
        error
            .to_string()
            .starts_with("the transport did not accept the answer"),
        "{error}"
    );
}

#[tokio::test]
async fn an_answer_without_an_offer_is_refused() {
    let mut transport = WebRtcTransport::with_local_address(LOOPBACK, ReceiveBuffer::default())
        .await
        .unwrap();

    let error = transport.accept_answer("v=0\r\n").unwrap_err();

    assert_eq!(
        error.to_string(),
        "the transport did not accept the answer: no offer is waiting for an answer"
    );
}

/// The caller's other branch wins, and `next_event`'s future is dropped:
/// the socket is unread from then until the next call (T154).
#[tokio::test]
async fn a_dropped_wait_counts_as_unread_until_the_next_call() {
    let mut transport = WebRtcTransport::with_local_address(LOOPBACK, ReceiveBuffer::default())
        .await
        .unwrap();
    transport.measure();
    let other_branch = || tokio::time::sleep(Duration::from_millis(1));

    tokio::select! {
        _ = transport.next_event() => panic!("no peer, so no event"),
        () = other_branch() => {}
    }
    std::thread::sleep(Duration::from_millis(20));
    tokio::select! {
        _ = transport.next_event() => panic!("no peer, so no event"),
        () = other_branch() => {}
    }

    let figures = transport.socket_figures().unwrap();
    let unread = figures.unread.expect("one stretch");
    assert!(unread.max >= Duration::from_millis(20), "{unread:?}");
    assert!(figures.receive_buffer.is_some_and(|bytes| bytes > 0));
}

#[tokio::test]
async fn the_socket_is_not_measured_unless_asked() {
    let transport = WebRtcTransport::with_local_address(LOOPBACK, ReceiveBuffer::default())
        .await
        .unwrap();

    assert_eq!(transport.socket_figures(), None);
}

/// The transport asks for the receive buffer it is given (T155, #194); the
/// system may cap it, never below its own default.
#[tokio::test]
async fn the_socket_receive_buffer_is_at_least_the_default() {
    let plain = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let default = socket2::SockRef::from(&plain).recv_buffer_size().unwrap();
    let size = ReceiveBuffer::from_kib(4096).unwrap();
    let mut transport = WebRtcTransport::with_local_address(LOOPBACK, size)
        .await
        .unwrap();
    transport.measure();

    let own = transport.socket_figures().unwrap().receive_buffer.unwrap();

    println!("default {default} bytes, the transport's {own} bytes");
    assert!(own >= default, "{own} < {default}");
}
