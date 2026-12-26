//! The `record` subcommand: connect to a console and write its video to a
//! file.

use std::{
    io::{self, Write},
    time::Duration,
};

use seriousx_core::{EncodedVideoFrame, Transport, TransportError};
use seriousx_signalling::{SignallingClient, SignallingError};

use crate::{
    live_session::{self, FIGURES_INTERVAL, FrameSink, LiveError, LiveOptions, Received, Wants},
    session::SessionError,
};

pub use crate::live_session::MessageCapture;

/// What the caller chooses for one recording.
#[derive(Clone, Copy)]
pub struct RecordOptions<'a> {
    /// The name or the server ID of the console. Without it the account
    /// must have one console.
    pub console: Option<&'a str>,
    /// Chooses among several consoles when none was named.
    pub ask_console: Option<crate::session::AskConsole<'a>>,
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

impl From<LiveError<io::Error>> for RecordError {
    fn from(error: LiveError<io::Error>) -> Self {
        match error {
            LiveError::Session(error) => RecordError::Session(error),
            LiveError::Signalling(error) => RecordError::Signalling(error),
            LiveError::Transport(error) => RecordError::Transport(error),
            LiveError::NoCandidate => RecordError::NoCandidate,
            LiveError::Frames(error) => RecordError::Frames(error),
            LiveError::Output(error) => RecordError::Output(error),
        }
    }
}

/// A data rate over less time than this says nothing about the stream.
const MIN_RATE_SPAN: Duration = Duration::from_secs(1);

/// What was written to the file.
type Written = Received;

/// Writes each frame to the video file, in Annex B form.
struct VideoFile<'a, W>(&'a mut W);

impl<W: Write> FrameSink for VideoFile<'_, W> {
    type Error = io::Error;

    fn take(&mut self, frame: EncodedVideoFrame) -> Result<Wants, io::Error> {
        self.0.write_all(&frame.data)?;
        Ok(Wants::Nothing)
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
    let connected_note = format!(
        "Connected. Recording for up to {} seconds.",
        options.duration.as_secs()
    );
    let live = LiveOptions {
        console: options.console,
        ask_console: options.ask_console,
        cloud_title: None,
        timeout: options.timeout,
        keepalive_interval: options.keepalive_interval,
        keyframe_interval: options.keyframe_interval,
        // The recording shows no warning.
        figures_interval: FIGURES_INTERVAL,
        console_messages: options.console_messages,
        connected_note: &connected_note,
    };
    let mut file = VideoFile(frames);
    let written = live_session::run_live(
        client,
        transport,
        &live,
        &mut file,
        None,
        tokio::time::sleep(options.duration),
        out,
    )
    .await?;
    report(out, &written)?;
    if written.frames == 0 {
        return Err(RecordError::NoVideo);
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
    use std::time::Instant;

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
            ..Written::default()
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
            ..Written::default()
        };

        assert_eq!(
            report_text(&written),
            "Frames written: 2 (10 bytes).\nFrames after a gap in the stream: 1.\n"
        );
    }
}
