//! The transport trait can be implemented and driven without a WebRTC backend.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

use seriousx_core::{
    Channel, EncodedVideoFrame, IceCandidate, Transport, TransportError, TransportEvent,
};

/// A transport that replays a fixed list of events and records what it is given.
#[derive(Default)]
struct ScriptedTransport {
    events: VecDeque<TransportEvent>,
    open: Vec<Channel>,
    answer: Option<String>,
    remote_candidates: Vec<IceCandidate>,
    sent: Vec<(Channel, Vec<u8>)>,
    keyframe_requests: usize,
}

impl Transport for ScriptedTransport {
    fn create_offer(&mut self) -> Result<String, TransportError> {
        Ok("offer".to_owned())
    }

    fn local_candidates(&self) -> Vec<IceCandidate> {
        vec![candidate("candidate:1 1 udp 1 192.0.2.1 50000 typ host")]
    }

    fn accept_answer(&mut self, sdp: &str) -> Result<(), TransportError> {
        self.answer = Some(sdp.to_owned());
        Ok(())
    }

    fn add_remote_candidate(&mut self, candidate: &IceCandidate) -> Result<(), TransportError> {
        self.remote_candidates.push(candidate.clone());
        Ok(())
    }

    async fn next_event(&mut self) -> Result<TransportEvent, TransportError> {
        let event = self.events.pop_front().unwrap_or(TransportEvent::Closed);
        if let TransportEvent::ChannelOpen(channel) = &event {
            self.open.push(*channel);
        }
        Ok(event)
    }

    fn send(&mut self, channel: Channel, data: &[u8]) -> Result<(), TransportError> {
        if !self.open.contains(&channel) {
            return Err(TransportError::ChannelNotOpen(channel));
        }
        self.sent.push((channel, data.to_vec()));
        Ok(())
    }

    fn request_keyframe(&mut self) -> Result<(), TransportError> {
        self.keyframe_requests += 1;
        Ok(())
    }
}

fn candidate(text: &str) -> IceCandidate {
    IceCandidate {
        candidate: text.to_owned(),
        sdp_mid: Some("0".to_owned()),
        sdp_m_line_index: Some(0),
        username_fragment: None,
    }
}

fn frame(contiguous: bool) -> EncodedVideoFrame {
    EncodedVideoFrame {
        data: Arc::from([0, 0, 0, 1, 0x65].as_slice()),
        timestamp: 90_000,
        received_at: Instant::now(),
        contiguous,
    }
}

/// Connects, greets on the message channel, and asks for a keyframe after a gap.
async fn run_to_end<T: Transport>(transport: &mut T) -> Result<usize, TransportError> {
    transport.create_offer()?;
    transport.accept_answer("answer")?;
    transport.add_remote_candidate(&candidate("candidate:2 1 udp 1 192.0.2.2 9002 typ host"))?;

    let mut frames = 0;
    loop {
        match transport.next_event().await? {
            TransportEvent::ChannelOpen(Channel::Message) => {
                transport.send(Channel::Message, b"hello")?;
            }
            TransportEvent::VideoFrame(frame) => {
                frames += 1;
                if !frame.contiguous {
                    transport.request_keyframe()?;
                }
            }
            TransportEvent::Closed => return Ok(frames),
            _ => {}
        }
    }
}

#[tokio::test]
async fn a_caller_drives_any_transport_through_the_trait() {
    let mut transport = ScriptedTransport {
        events: VecDeque::from([
            TransportEvent::Connected,
            TransportEvent::ChannelOpen(Channel::Message),
            TransportEvent::VideoFrame(frame(true)),
            TransportEvent::VideoFrame(frame(false)),
        ]),
        ..ScriptedTransport::default()
    };

    let frames = run_to_end(&mut transport).await.expect("the run succeeds");

    assert_eq!(frames, 2);
    assert_eq!(transport.answer.as_deref(), Some("answer"));
    assert_eq!(transport.remote_candidates.len(), 1);
    assert_eq!(transport.sent, [(Channel::Message, b"hello".to_vec())]);
    assert_eq!(transport.keyframe_requests, 1);
}

#[tokio::test]
async fn sending_on_a_channel_that_is_not_open_is_an_error() {
    let mut transport = ScriptedTransport::default();

    let error = transport
        .send(Channel::Input, b"x")
        .expect_err("the channel is not open");

    assert_eq!(error.to_string(), "the input channel is not open");
}

#[test]
fn channels_are_listed_in_the_order_the_client_opens_them() {
    let names: Vec<String> = Channel::ALL.iter().map(ToString::to_string).collect();

    assert_eq!(names, ["chat", "control", "input", "message"]);
}
