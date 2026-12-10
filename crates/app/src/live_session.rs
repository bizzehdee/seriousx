//! One live session with a console: the console's choice, the session's
//! start and stop, the connection, and the stream of video frames until the
//! caller ends it.

use std::{
    future::Future,
    io::{self, Write},
    time::{Duration, Instant},
};

use seriousx_core::{Channel, EncodedVideoFrame, Transport, TransportError, TransportEvent};
use seriousx_signalling::{Keepalive, Session, SignallingClient, SignallingError};
use seriousx_transport::{Handshake, keyframe_request};

use crate::session::{self, SessionError};

/// Receives a message of the console, as it arrived.
pub type MessageCapture<'a> = &'a dyn Fn(&[u8]);

/// Takes each video frame of a session as it arrives.
pub trait FrameSink {
    /// Why the sink could not take a frame. It ends the session.
    type Error;

    fn take(&mut self, frame: EncodedVideoFrame) -> Result<(), Self::Error>;
}

/// What the caller chooses for one session.
#[derive(Clone, Copy)]
pub struct LiveOptions<'a> {
    /// The name or the server ID of the console. Without it the account
    /// must have one console.
    pub console: Option<&'a str>,
    /// How long to wait for the session, for the SDP answer and for the
    /// console's candidates, each.
    pub timeout: Duration,
    /// The time between two keepalive requests.
    pub keepalive_interval: Duration,
    /// The time between two keyframe requests.
    pub keyframe_interval: Duration,
    /// Receives each message that the console sends on the message channel,
    /// as it arrived. A message can name what the console is running, so the
    /// function must keep it private.
    pub console_messages: Option<MessageCapture<'a>>,
    /// The line written once the connection is up.
    pub connected_note: &'a str,
}

/// Why a session failed. `E` is the error of the frame sink.
#[derive(Debug, thiserror::Error)]
pub enum LiveError<E> {
    /// The console could not be chosen, or the session failed.
    #[error(transparent)]
    Session(#[from] SessionError),
    /// The SDP or the candidates could not be exchanged, or a keepalive
    /// request failed.
    #[error("the streaming service did not complete a request for the connection")]
    Signalling(#[source] SignallingError),
    /// The connection to the console failed.
    #[error("the connection to the console failed")]
    Transport(#[from] TransportError),
    /// The console named no candidate that the client can use.
    #[error("the console named no network address that the client can use")]
    NoCandidate,
    /// The sink could not take a frame.
    #[error("a video frame could not be used")]
    Frames(#[source] E),
    /// The progress could not be written to the output.
    #[error("the output could not be written")]
    Output(#[from] io::Error),
}

/// What arrived in one session.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Received {
    pub frames: u64,
    pub bytes: u64,
    /// Frames that followed a gap in the stream.
    pub after_gap: u64,
    pub first: Option<Instant>,
    pub last: Option<Instant>,
}

/// The state of one stream: the handshake and the sink.
struct Stream<'a, S> {
    handshake: Handshake,
    console_messages: Option<MessageCapture<'a>>,
    sink: &'a mut S,
    received: Received,
    connected: bool,
    closed: bool,
}

impl<S: FrameSink> Stream<'_, S> {
    fn on_event<T: Transport>(
        &mut self,
        transport: &mut T,
        event: TransportEvent,
    ) -> Result<(), LiveError<S::Error>> {
        self.handshake.handle(transport, &event, Instant::now())?;
        match event {
            TransportEvent::Connected => self.connected = true,
            TransportEvent::ChannelMessage {
                channel: Channel::Message,
                data,
            } => {
                if let Some(capture) = self.console_messages {
                    capture(&data);
                }
            }
            TransportEvent::VideoFrame(frame) => {
                self.received.frames += 1;
                self.received.bytes += frame.data.len() as u64;
                self.received.after_gap += u64::from(!frame.contiguous);
                self.received.first.get_or_insert(frame.received_at);
                self.received.last = Some(frame.received_at);
                self.sink.take(frame).map_err(LiveError::Frames)?;
            }
            TransportEvent::Closed => self.closed = true,
            _ => {}
        }
        Ok(())
    }
}

/// Starts a session on a console, connects, and gives each video frame to
/// `sink` until `until` completes or the connection ends.
///
/// The session is stopped whatever happens after its start. `out` receives
/// the progress, and no token, SDP or network address.
pub async fn run_live<T: Transport, S: FrameSink>(
    client: &SignallingClient,
    transport: &mut T,
    options: &LiveOptions<'_>,
    sink: &mut S,
    until: impl Future<Output = ()>,
    out: &mut impl Write,
) -> Result<Received, LiveError<S::Error>> {
    let list = client.consoles().await.map_err(SessionError::Consoles)?;
    let console = session::choose(&list.consoles, options.console)?;
    writeln!(out, "Starting a session on {}.", console.name())?;
    out.flush()?;
    let session = client
        .start_session(console)
        .await
        .map_err(SessionError::Start)?;

    let streamed = stream(client, transport, &session, options, sink, until, out).await;
    let stopped = client.stop_session(session).await;
    writeln!(
        out,
        "{}",
        match stopped {
            Ok(()) => "The session is stopped.",
            Err(_) => "The session could not be stopped.",
        }
    )?;

    // A stream that failed is the error to report, also when the stop
    // failed as well.
    let received = streamed?;
    stopped.map_err(SessionError::Stop)?;
    Ok(received)
}

async fn stream<T: Transport, S: FrameSink>(
    client: &SignallingClient,
    transport: &mut T,
    session: &Session,
    options: &LiveOptions<'_>,
    sink: &mut S,
    until: impl Future<Output = ()>,
    out: &mut impl Write,
) -> Result<Received, LiveError<S::Error>> {
    client
        .wait_until_ready(session, options.timeout, tokio::time::sleep, Instant::now)
        .await
        .map_err(SessionError::NotReady)?;
    writeln!(out, "The session is ready. Connecting to the console.")?;
    out.flush()?;
    negotiate(client, transport, session, options.timeout).await?;

    let mut stream = Stream {
        handshake: Handshake::new(Instant::now()),
        console_messages: options.console_messages,
        sink,
        received: Received::default(),
        connected: false,
        closed: false,
    };
    let start = tokio::time::Instant::now();
    tokio::pin!(until);
    let mut keepalive = tokio::time::interval_at(
        start + options.keepalive_interval,
        options.keepalive_interval,
    );
    let mut keyframe =
        tokio::time::interval_at(start + options.keyframe_interval, options.keyframe_interval);
    let mut announced = false;

    while !stream.closed {
        tokio::select! {
            event = transport.next_event() => stream.on_event(transport, event?)?,
            () = &mut until => break,
            _ = keepalive.tick() => {
                // The transport is read while the request runs, so that no
                // video packet waits in the socket for the round trip.
                let call = client.send_keepalive(session);
                tokio::pin!(call);
                let outcome = loop {
                    tokio::select! {
                        outcome = &mut call => break outcome,
                        event = transport.next_event() => stream.on_event(transport, event?)?,
                    }
                };
                if outcome.map_err(LiveError::Signalling)? == Keepalive::Ended {
                    writeln!(out, "The streaming service ended the session.")?;
                    break;
                }
            }
            _ = keyframe.tick(), if stream.handshake.is_complete() => {
                transport.send(Channel::Control, &keyframe_request())?;
            }
        }
        if stream.connected && !announced {
            writeln!(out, "{}", options.connected_note)?;
            out.flush()?;
            announced = true;
        }
    }
    if stream.closed {
        writeln!(out, "The connection to the console ended.")?;
    }
    Ok(stream.received)
}

/// Exchanges the offer and the candidates with the console.
async fn negotiate<T: Transport, E>(
    client: &SignallingClient,
    transport: &mut T,
    session: &Session,
    timeout: Duration,
) -> Result<(), LiveError<E>> {
    let offer = transport.create_offer()?;
    let answer = client
        .exchange_sdp(session, &offer, timeout, tokio::time::sleep, Instant::now)
        .await
        .map_err(LiveError::Signalling)?;
    transport.accept_answer(&answer)?;

    let candidates = client
        .exchange_ice(
            session,
            &transport.local_candidates(),
            timeout,
            tokio::time::sleep,
            Instant::now,
        )
        .await
        .map_err(LiveError::Signalling)?;
    let mut usable = 0;
    for candidate in &candidates {
        // One candidate that cannot be read must not end the connection:
        // another may work.
        match transport.add_remote_candidate(candidate) {
            Ok(()) => usable += 1,
            Err(_) => tracing::warn!("a candidate of the console was not accepted"),
        }
    }
    if usable == 0 {
        return Err(LiveError::NoCandidate);
    }
    Ok(())
}
