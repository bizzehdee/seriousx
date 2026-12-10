//! The `record` subcommand: connect to a console and write its video to a
//! file.

use std::{
    io::{self, Write},
    time::{Duration, Instant},
};

use seriousx_core::{Channel, Transport, TransportError, TransportEvent};
use seriousx_signalling::{Keepalive, Session, SignallingClient, SignallingError};
use seriousx_transport::{Handshake, keyframe_request};

use crate::session::{self, SessionError};

/// Receives a message of the console, as it arrived.
pub type MessageCapture<'a> = &'a dyn Fn(&[u8]);

/// What the caller chooses for one recording.
#[derive(Clone, Copy)]
pub struct RecordOptions<'a> {
    /// The name or the server ID of the console. Without it the account
    /// must have one console.
    pub console: Option<&'a str>,
    /// How long to wait for the session, for the SDP answer and for the
    /// console's candidates, each.
    pub timeout: Duration,
    /// How long to record.
    pub duration: Duration,
    /// The time between two keepalive requests.
    pub keepalive_interval: Duration,
    /// The time between two keyframe requests.
    pub keyframe_interval: Duration,
    /// Receives each message that the console sends on the message channel,
    /// as it arrived. A message can name what the console is running, so the
    /// function must keep it private.
    pub console_messages: Option<MessageCapture<'a>>,
}

/// The subcommand could not record.
#[derive(Debug, thiserror::Error)]
pub enum RecordError {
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
    /// The connection ran and no video frame arrived.
    #[error("the console sent no video")]
    NoVideo,
    /// A frame could not be written to the file.
    #[error("the video file could not be written")]
    Frames(#[source] io::Error),
    /// The result could not be written to the output.
    #[error("the output could not be written")]
    Output(#[from] io::Error),
}

/// A data rate over less time than this says nothing about the stream.
const MIN_RATE_SPAN: Duration = Duration::from_secs(1);

/// What was written to the file.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Written {
    frames: u64,
    bytes: u64,
    /// Frames that followed a gap in the stream.
    after_gap: u64,
    first: Option<Instant>,
    last: Option<Instant>,
}

/// The state of one recording: the handshake and the file.
struct Recorder<'a, W> {
    handshake: Handshake,
    console_messages: Option<MessageCapture<'a>>,
    frames: &'a mut W,
    written: Written,
    connected: bool,
    closed: bool,
}

impl<W: Write> Recorder<'_, W> {
    fn on_event<T: Transport>(
        &mut self,
        transport: &mut T,
        event: TransportEvent,
    ) -> Result<(), RecordError> {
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
                self.frames
                    .write_all(&frame.data)
                    .map_err(RecordError::Frames)?;
                self.written.frames += 1;
                self.written.bytes += frame.data.len() as u64;
                self.written.after_gap += u64::from(!frame.contiguous);
                self.written.first.get_or_insert(frame.received_at);
                self.written.last = Some(frame.received_at);
            }
            TransportEvent::Closed => self.closed = true,
            _ => {}
        }
        Ok(())
    }
}

/// Connects to a console and writes its video frames to `frames` for the
/// chosen time.
///
/// The session is stopped whatever happens after its start. `frames`
/// receives each frame in Annex B form, in arrival order. `out` receives
/// the progress and the report, and no token, SDP or network address.
pub async fn run_record<T: Transport>(
    client: &SignallingClient,
    transport: &mut T,
    options: &RecordOptions<'_>,
    frames: &mut impl Write,
    out: &mut impl Write,
) -> Result<(), RecordError> {
    let list = client.consoles().await.map_err(SessionError::Consoles)?;
    let console = session::choose(&list.consoles, options.console)?;
    writeln!(out, "Starting a session on {}.", console.name())?;
    out.flush()?;
    let session = client
        .start_session(console)
        .await
        .map_err(SessionError::Start)?;

    let recorded = record(client, transport, &session, options, frames, out).await;
    let stopped = client.stop_session(session).await;
    writeln!(
        out,
        "{}",
        match stopped {
            Ok(()) => "The session is stopped.",
            Err(_) => "The session could not be stopped.",
        }
    )?;

    // A recording that failed is the error to report, also when the stop
    // failed as well.
    let written = recorded?;
    stopped.map_err(SessionError::Stop)?;
    report(out, &written)?;
    if written.frames == 0 {
        return Err(RecordError::NoVideo);
    }
    Ok(())
}

async fn record<T: Transport>(
    client: &SignallingClient,
    transport: &mut T,
    session: &Session,
    options: &RecordOptions<'_>,
    frames: &mut impl Write,
    out: &mut impl Write,
) -> Result<Written, RecordError> {
    client
        .wait_until_ready(session, options.timeout, tokio::time::sleep, Instant::now)
        .await
        .map_err(SessionError::NotReady)?;
    writeln!(out, "The session is ready. Connecting to the console.")?;
    out.flush()?;
    negotiate(client, transport, session, options.timeout).await?;

    let mut recorder = Recorder {
        handshake: Handshake::new(Instant::now()),
        console_messages: options.console_messages,
        frames,
        written: Written::default(),
        connected: false,
        closed: false,
    };
    let start = tokio::time::Instant::now();
    let end = tokio::time::sleep_until(start + options.duration);
    tokio::pin!(end);
    let mut keepalive = tokio::time::interval_at(
        start + options.keepalive_interval,
        options.keepalive_interval,
    );
    let mut keyframe =
        tokio::time::interval_at(start + options.keyframe_interval, options.keyframe_interval);
    let mut announced = false;

    while !recorder.closed {
        tokio::select! {
            event = transport.next_event() => recorder.on_event(transport, event?)?,
            () = &mut end => break,
            _ = keepalive.tick() => {
                // The transport is read while the request runs, so that no
                // video packet waits in the socket for the round trip.
                let call = client.send_keepalive(session);
                tokio::pin!(call);
                let outcome = loop {
                    tokio::select! {
                        outcome = &mut call => break outcome,
                        event = transport.next_event() => recorder.on_event(transport, event?)?,
                    }
                };
                if outcome.map_err(RecordError::Signalling)? == Keepalive::Ended {
                    writeln!(out, "The streaming service ended the session.")?;
                    break;
                }
            }
            _ = keyframe.tick(), if recorder.handshake.is_complete() => {
                transport.send(Channel::Control, &keyframe_request())?;
            }
        }
        if recorder.connected && !announced {
            writeln!(
                out,
                "Connected. Recording for up to {} seconds.",
                options.duration.as_secs()
            )?;
            out.flush()?;
            announced = true;
        }
    }
    if recorder.closed {
        writeln!(out, "The connection to the console ended.")?;
    }
    Ok(recorder.written)
}

/// Exchanges the offer and the candidates with the console.
async fn negotiate<T: Transport>(
    client: &SignallingClient,
    transport: &mut T,
    session: &Session,
    timeout: Duration,
) -> Result<(), RecordError> {
    let offer = transport.create_offer()?;
    let answer = client
        .exchange_sdp(session, &offer, timeout, tokio::time::sleep, Instant::now)
        .await
        .map_err(RecordError::Signalling)?;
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
        .map_err(RecordError::Signalling)?;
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
        return Err(RecordError::NoCandidate);
    }
    Ok(())
}

fn report(out: &mut impl Write, written: &Written) -> io::Result<()> {
    writeln!(
        out,
        "Frames written: {} ({} bytes).",
        written.frames, written.bytes
    )?;
    if written.after_gap > 0 {
        writeln!(
            out,
            "Frames after a gap in the stream: {}.",
            written.after_gap
        )?;
    }
    if let (Some(first), Some(last)) = (written.first, written.last) {
        let span = last.saturating_duration_since(first);
        if span >= MIN_RATE_SPAN {
            let seconds = span.as_secs_f64();
            writeln!(
                out,
                "Video data rate: {:.2} MB per second over {seconds:.1} seconds.",
                written.bytes as f64 / 1_000_000.0 / seconds
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report_text(written: &Written) -> String {
        let mut out = Vec::new();
        report(&mut out, written).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn the_report_gives_the_frames_the_bytes_and_the_data_rate() {
        let first = Instant::now();
        let written = Written {
            frames: 120,
            bytes: 3_000_000,
            after_gap: 0,
            first: Some(first),
            last: Some(first + Duration::from_secs(2)),
        };

        assert_eq!(
            report_text(&written),
            "Frames written: 120 (3000000 bytes).\n\
             Video data rate: 1.50 MB per second over 2.0 seconds.\n"
        );
    }

    #[test]
    fn the_report_names_frames_after_a_gap_and_gives_no_rate_for_a_short_time() {
        let first = Instant::now();
        let written = Written {
            frames: 2,
            bytes: 10,
            after_gap: 1,
            first: Some(first),
            last: Some(first + Duration::from_millis(999)),
        };

        assert_eq!(
            report_text(&written),
            "Frames written: 2 (10 bytes).\nFrames after a gap in the stream: 1.\n"
        );
    }
}
