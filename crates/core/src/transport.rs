use std::{future::Future, time::Duration};

use crate::{Channel, EncodedAudioPacket, EncodedVideoFrame, IceCandidate, TransportError};

/// What a transport reports to its caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportEvent {
    /// The connection to the console is up.
    Connected,
    /// A data channel is open and can carry messages.
    ChannelOpen(Channel),
    /// The console sent a message on a data channel.
    ChannelMessage { channel: Channel, data: Vec<u8> },
    /// One complete video frame arrived.
    VideoFrame(EncodedVideoFrame),
    /// One audio packet arrived.
    AudioPacket(EncodedAudioPacket),
    /// The connection ended. No further event follows.
    Closed,
}

/// How the connection to the console is doing, from the transport's
/// latest statistics (#216).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ConnectionFigures {
    /// The fraction of the video's packets lost, from 0 to 1, in the last
    /// receiver report.
    pub loss: Option<f32>,
    /// The round trip to the console, when the transport knows it.
    pub round_trip: Option<Duration>,
}

/// The WebRTC connection to the console.
///
/// The transport keeps no queue towards its caller. `next_event` drives the
/// network until one event exists and returns it, so a frame reaches the
/// caller as soon as its last packet is in.
pub trait Transport {
    /// Writes the SDP offer. Call it once, before any other method.
    fn create_offer(&mut self) -> Result<String, TransportError>;

    /// The client's own candidates, for the streaming server.
    fn local_candidates(&self) -> Vec<IceCandidate>;

    /// Applies the SDP answer of the console.
    fn accept_answer(&mut self, sdp: &str) -> Result<(), TransportError>;

    /// Adds one candidate of the console.
    fn add_remote_candidate(&mut self, candidate: &IceCandidate) -> Result<(), TransportError>;

    /// Waits for the next event.
    ///
    /// The future is safe to drop before it completes: no event is lost. A
    /// caller that has something to send drops it, sends, and calls again.
    fn next_event(&mut self) -> impl Future<Output = Result<TransportEvent, TransportError>>;

    /// Sends one message on an open data channel.
    fn send(&mut self, channel: Channel, data: &[u8]) -> Result<(), TransportError>;

    /// Asks the console's video sender for a new keyframe.
    fn request_keyframe(&mut self) -> Result<(), TransportError>;

    /// The connection's latest figures (#216); none from a transport that
    /// keeps none, or before its first statistics.
    fn connection_figures(&self) -> Option<ConnectionFigures> {
        None
    }
}
