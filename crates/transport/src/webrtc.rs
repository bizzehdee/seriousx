//! The `str0m` transport: one loop that owns the UDP socket and the timers.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    time::Instant,
};

use seriousx_core::{
    Channel, ConnectionFigures, EncodedAudioPacket, EncodedVideoFrame, IceCandidate,
    SLOW_PRESENT_STEP, Transport, TransportError, TransportEvent,
};
use str0m::{
    Candidate, Event, IceConnectionState, Input, Output, Rtc,
    change::{SdpAnswer, SdpPendingOffer},
    channel::ChannelId,
    media::{KeyframeRequestKind, MediaData, Mid},
    net::{Protocol, Receive},
    stats::MediaIngressStats,
};
use tokio::net::UdpSocket;

use crate::{
    channel_spec::by_label,
    local_address::default_route_address,
    offer::{rtc_config, write_offer},
    receive_buffer::ReceiveBuffer,
    remote_candidate,
    socket_measure::{SocketFigures, SocketMeasure},
};

/// Larger than any UDP packet that a WebRTC peer sends.
const RECEIVE_BUFFER_BYTES: usize = 2000;

/// What `create_offer` leaves for the later steps.
struct Negotiation {
    pending: Option<SdpPendingOffer>,
    video: Mid,
    audio: Mid,
    /// The section that the client's candidate is sent under.
    first_mid: String,
    username_fragment: String,
}

/// The WebRTC connection to the console, made with `str0m`.
pub struct WebRtcTransport {
    rtc: Rtc,
    socket: UdpSocket,
    /// The address in the client's candidate.
    local: SocketAddr,
    candidate: String,
    negotiation: Option<Negotiation>,
    channels: HashMap<ChannelId, Channel>,
    buffer: Vec<u8>,
    /// When the newest packet arrived.
    received_at: Instant,
    closed: bool,
    /// Whether the data channels refused the last message, their buffer full.
    refusing: bool,
    /// With `play --measure`: the socket's figures (T154).
    measure: Option<SocketMeasure>,
    /// The video's latest statistics (#216).
    figures: Option<ConnectionFigures>,
}

impl WebRtcTransport {
    /// Opens a UDP socket that asks for `receive_buffer`, and names the
    /// address of the default route in the client's candidate.
    pub async fn new(receive_buffer: ReceiveBuffer) -> Result<Self, TransportError> {
        let address = default_route_address().map_err(TransportError::Socket)?;
        Self::with_local_address(address, receive_buffer).await
    }

    /// Opens a UDP socket on every IPv4 interface that asks for
    /// `receive_buffer`, and names `address` in the client's candidate.
    pub async fn with_local_address(
        address: IpAddr,
        receive_buffer: ReceiveBuffer,
    ) -> Result<Self, TransportError> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
            .await
            .map_err(TransportError::Socket)?;
        set_receive_buffer(&socket, receive_buffer);
        let port = socket.local_addr().map_err(TransportError::Socket)?.port();
        let local = SocketAddr::new(address, port);

        let now = Instant::now();
        let mut rtc = rtc_config().build(now);
        let candidate = Candidate::host(local, "udp")
            .map_err(|error| TransportError::Candidate(error.to_string()))?;
        let candidate = rtc
            .add_local_candidate(candidate)
            .map(Candidate::to_sdp_string)
            .ok_or_else(|| TransportError::Candidate("the local address was refused".to_owned()))?;

        Ok(Self {
            rtc,
            socket,
            local,
            candidate,
            negotiation: None,
            channels: HashMap::new(),
            buffer: vec![0; RECEIVE_BUFFER_BYTES],
            received_at: now,
            closed: false,
            refusing: false,
            measure: None,
            figures: None,
        })
    }

    /// Starts measuring the socket: the stretches in which it is not read,
    /// and the time to handle each packet (T154).
    pub fn measure(&mut self) {
        let receive_buffer = socket2::SockRef::from(&self.socket).recv_buffer_size().ok();
        self.measure = Some(SocketMeasure::new(receive_buffer));
    }

    /// The socket's figures so far; none unless [`Self::measure`] was called.
    pub fn socket_figures(&self) -> Option<SocketFigures> {
        self.measure.as_ref().map(SocketMeasure::figures)
    }

    /// Turns an event of `str0m` into an event for the caller, when the
    /// caller has a use for it.
    fn event(&mut self, event: Event) -> Option<TransportEvent> {
        match event {
            Event::Connected => Some(TransportEvent::Connected),
            Event::IceConnectionStateChange(IceConnectionState::Disconnected) => {
                tracing::info!("the connection to the console is lost");
                self.closed = true;
                Some(TransportEvent::Closed)
            }
            Event::ChannelOpen(id, label) => {
                let Some(channel) = by_label(&label) else {
                    tracing::warn!("a data channel with an unknown label opened");
                    return None;
                };
                self.channels.insert(id, channel);
                Some(TransportEvent::ChannelOpen(channel))
            }
            Event::ChannelData(data) => {
                let channel = *self.channels.get(&data.id)?;
                Some(TransportEvent::ChannelMessage {
                    channel,
                    data: data.data,
                })
            }
            Event::ChannelClose(id) => {
                if let Some(channel) = self.channels.remove(&id) {
                    tracing::info!(%channel, "a data channel closed");
                }
                None
            }
            Event::MediaData(data) => self.media(data),
            Event::MediaIngressStats(stats) => {
                let video = self.negotiation.as_ref()?.video;
                if let Some(figures) = video_figures(&stats, video) {
                    self.figures = Some(figures);
                }
                None
            }
            _ => None,
        }
    }

    /// One depacketised frame of the video section, or one packet of the
    /// audio section. `str0m` releases a frame while it handles the packet
    /// that completes it, so the arrival time of the newest packet is the
    /// arrival time of the frame's last packet.
    fn media(&self, data: MediaData) -> Option<TransportEvent> {
        let negotiation = self.negotiation.as_ref()?;
        if data.mid == negotiation.video {
            Some(TransportEvent::VideoFrame(EncodedVideoFrame {
                data: data.data,
                timestamp: data.time.numer(),
                received_at: self.received_at,
                contiguous: data.contiguous,
            }))
        } else if data.mid == negotiation.audio {
            Some(TransportEvent::AudioPacket(EncodedAudioPacket {
                data: data.data,
                timestamp: data.time.numer(),
                received_at: self.received_at,
                contiguous: data.contiguous,
            }))
        } else {
            None
        }
    }

    fn channel_id(&self, channel: Channel) -> Option<ChannelId> {
        self.channels
            .iter()
            .find_map(|(id, open)| (*open == channel).then_some(*id))
    }
}

/// The connection figures in `stats`, when they are the video section's,
/// `video` (#216).
fn video_figures(stats: &MediaIngressStats, video: Mid) -> Option<ConnectionFigures> {
    (stats.mid == video).then_some(ConnectionFigures {
        loss: stats.loss,
        round_trip: stats.rtt,
    })
}

fn connection(error: impl ToString) -> TransportError {
    TransportError::Connection(error.to_string())
}

impl Transport for WebRtcTransport {
    fn create_offer(&mut self) -> Result<String, TransportError> {
        let offered = write_offer(&mut self.rtc)?;
        let first_mid = offered
            .offer
            .to_sdp_string()
            .lines()
            .find_map(|line| line.strip_prefix("a=mid:"))
            .unwrap_or_default()
            .to_owned();
        self.negotiation = Some(Negotiation {
            pending: Some(offered.pending),
            video: offered.video,
            audio: offered.audio,
            first_mid,
            username_fragment: self.rtc.direct_api().local_ice_credentials().ufrag,
        });
        Ok(offered.offer.to_sdp_string())
    }

    fn local_candidates(&self) -> Vec<IceCandidate> {
        let negotiation = self.negotiation.as_ref();
        vec![IceCandidate {
            candidate: self.candidate.clone(),
            sdp_mid: negotiation.map(|negotiation| negotiation.first_mid.clone()),
            sdp_m_line_index: Some(0),
            username_fragment: negotiation.map(|negotiation| negotiation.username_fragment.clone()),
        }]
    }

    fn accept_answer(&mut self, sdp: &str) -> Result<(), TransportError> {
        let pending = self
            .negotiation
            .as_mut()
            .and_then(|negotiation| negotiation.pending.take())
            .ok_or_else(|| {
                TransportError::Answer("no offer is waiting for an answer".to_owned())
            })?;
        let answer = SdpAnswer::from_sdp_string(sdp)
            .map_err(|error| TransportError::Answer(error.to_string()))?;
        self.rtc
            .sdp_api()
            .accept_answer(pending, answer)
            .map_err(|error| TransportError::Answer(error.to_string()))
    }

    fn add_remote_candidate(&mut self, candidate: &IceCandidate) -> Result<(), TransportError> {
        for candidate in remote_candidate::parse(&candidate.candidate)? {
            self.rtc.add_remote_candidate(candidate);
        }
        Ok(())
    }

    async fn next_event(&mut self) -> Result<TransportEvent, TransportError> {
        let _away = self
            .measure
            .as_mut()
            .map(|measure| measure.back(Instant::now()));
        loop {
            if self.closed || !self.rtc.is_alive() {
                self.closed = true;
                return Ok(TransportEvent::Closed);
            }

            // Nothing in this block waits, so dropping the future here
            // loses no event. A packet that the socket cannot take at once
            // is dropped, as the network may drop any packet.
            let timeout = loop {
                match self.rtc.poll_output().map_err(connection)? {
                    Output::Transmit(transmit) => {
                        if let Err(error) = self
                            .socket
                            .try_send_to(&transmit.contents, transmit.destination)
                        {
                            tracing::debug!(kind = ?error.kind(), "a packet was not sent");
                        }
                    }
                    Output::Event(event) => {
                        if let Some(event) = self.event(event) {
                            return Ok(event);
                        }
                    }
                    Output::Timeout(timeout) => break timeout,
                }
            };

            tokio::select! {
                received = self.socket.recv_from(&mut self.buffer) => {
                    let (length, source) = received.map_err(TransportError::Socket)?;
                    self.received_at = Instant::now();
                    match Receive::new(Protocol::Udp, source, self.local, &self.buffer[..length]) {
                        Ok(receive) => {
                            self.rtc
                                .handle_input(Input::Receive(self.received_at, receive))
                                .map_err(connection)?;
                            if let Some(measure) = &mut self.measure {
                                measure.handled(self.received_at, Instant::now());
                            }
                            note_slow_packet(self.received_at);
                        }
                        Err(_) => tracing::debug!("a packet that is not WebRTC was ignored"),
                    }
                }
                () = tokio::time::sleep_until(timeout.into()) => {
                    self.rtc
                        .handle_input(Input::Timeout(Instant::now()))
                        .map_err(connection)?;
                }
            }
        }
    }

    fn send(&mut self, channel: Channel, data: &[u8]) -> Result<(), TransportError> {
        let id = self
            .channel_id(channel)
            .ok_or(TransportError::ChannelNotOpen(channel))?;
        let mut open = self
            .rtc
            .channel(id)
            .ok_or(TransportError::ChannelNotOpen(channel))?;
        // Every message is binary, as in the reference.
        let accepted = open.write(true, data).map_err(connection)?;
        // A full buffer takes no message, and the message is lost: said
        // once each time it starts (#225).
        if !accepted && !self.refusing {
            tracing::warn!(
                ?channel,
                "the data channels are full: messages are being lost"
            );
        }
        self.refusing = !accepted;
        Ok(())
    }

    fn connection_figures(&self) -> Option<ConnectionFigures> {
        self.figures
    }

    fn request_keyframe(&mut self) -> Result<(), TransportError> {
        let video = self
            .negotiation
            .as_ref()
            .map(|negotiation| negotiation.video)
            .ok_or_else(|| connection("no video section exists yet"))?;
        self.rtc
            .writer(video)
            .ok_or_else(|| connection("the video section is not ready"))?
            .request_keyframe(None, KeyframeRequestKind::Pli)
            .map_err(connection)
    }
}

/// Asks for `size` of receive buffer, so that a stall of the stream's
/// thread loses fewer packets (T155, #194), and logs what the system gave.
/// The system may cap it; a refusal leaves the system's size.
fn set_receive_buffer(socket: &UdpSocket, size: ReceiveBuffer) {
    let socket = socket2::SockRef::from(socket);
    if let Err(error) = socket.set_recv_buffer_size(size.bytes()) {
        tracing::debug!(kind = ?error.kind(), asked_kib = size.kib(), "the socket's receive buffer was not set");
    }
    match socket.recv_buffer_size() {
        Ok(bytes) => tracing::debug!(asked_kib = size.kib(), bytes, "the socket's receive buffer"),
        Err(error) => {
            tracing::debug!(kind = ?error.kind(), "the socket's receive buffer is unknown")
        }
    }
}

/// Logs the handling of a received packet as slow when it has taken longer
/// than [`SLOW_PRESENT_STEP`] since `received_at` (bug B21, step 2).
fn note_slow_packet(received_at: Instant) {
    let took = received_at.elapsed();
    if took > SLOW_PRESENT_STEP {
        tracing::warn!(
            step = "handle a received packet",
            ms = took.as_secs_f64() * 1000.0,
            "a step of the stream was slow"
        );
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn stats(mid: &str, loss: Option<f32>, rtt: Option<Duration>) -> MediaIngressStats {
        MediaIngressStats {
            mid: Mid::from(mid),
            rid: None,
            bytes: 0,
            packets: 0,
            firs: 0,
            plis: 0,
            nacks: 0,
            jitter: 0,
            rtt,
            loss,
            timestamp: Instant::now(),
            remote: None,
        }
    }

    #[test]
    fn the_video_sections_statistics_are_the_figures() {
        let video = Mid::from("1");
        let figures = video_figures(
            &stats("1", Some(0.07), Some(Duration::from_millis(40))),
            video,
        );

        assert_eq!(
            figures,
            Some(ConnectionFigures {
                loss: Some(0.07),
                round_trip: Some(Duration::from_millis(40)),
            })
        );
    }

    #[test]
    fn another_sections_statistics_are_left_out() {
        assert_eq!(
            video_figures(&stats("0", Some(0.5), None), Mid::from("1")),
            None
        );
    }

    #[tokio::test]
    async fn without_statistics_there_are_no_figures() {
        let transport = WebRtcTransport::with_local_address(
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            ReceiveBuffer::default(),
        )
        .await
        .unwrap();

        assert_eq!(transport.connection_figures(), None);
    }
}
