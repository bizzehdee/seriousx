//! The decoder on a thread of its own, so that the draw thread goes on
//! reading the socket while a frame decodes (T155).

use std::{
    io,
    sync::mpsc as std_mpsc,
    thread::{self, JoinHandle},
    time::Instant,
};

use seriousx_core::EncodedVideoFrame;
use seriousx_pipeline::{Decoded, RecoveringDecoder, RecoveryError};
use tokio::sync::mpsc;

/// What the decoder made of one frame, and its name then.
pub(crate) struct Outcome {
    pub(crate) decoded: Result<Decoded, RecoveryError>,
    pub(crate) decoder: &'static str,
}

/// The thread "seriousx decode", which runs a [`RecoveringDecoder`]: frames
/// go in, in order, and what it makes of each comes back, in order. The
/// thread ends after a failure that recovery could not mend, and when this
/// is dropped.
pub(crate) struct DecodeThread {
    frames: Option<std_mpsc::Sender<EncodedVideoFrame>>,
    outcomes: mpsc::UnboundedReceiver<Outcome>,
    thread: Option<JoinHandle<()>>,
}

impl DecodeThread {
    /// Starts the thread with `decoder`.
    pub(crate) fn start(mut decoder: RecoveringDecoder) -> io::Result<Self> {
        let (frames, incoming) = std_mpsc::channel::<EncodedVideoFrame>();
        let (outgoing, outcomes) = mpsc::unbounded_channel();
        let thread = thread::Builder::new()
            .name("seriousx decode".to_owned())
            .spawn(move || {
                while let Ok(frame) = incoming.recv() {
                    let started = Instant::now();
                    let decoded = decoder.submit(&frame);
                    crate::play::note_slow_stream_step("decode the frame", started);
                    let failed = decoded.is_err();
                    let outcome = Outcome {
                        decoded,
                        decoder: decoder.name(),
                    };
                    if outgoing.send(outcome).is_err() || failed {
                        break;
                    }
                }
            })?;
        Ok(Self {
            frames: Some(frames),
            outcomes,
            thread: Some(thread),
        })
    }

    /// Hands `frame` to the decoder. A thread that has ended takes nothing:
    /// its last outcome, or its end, tells why.
    pub(crate) fn submit(&self, frame: EncodedVideoFrame) {
        if let Some(frames) = &self.frames {
            let _ = frames.send(frame);
        }
    }

    /// The next outcome; none once the thread has ended and every outcome
    /// has been taken.
    pub(crate) async fn next(&mut self) -> Option<Outcome> {
        self.outcomes.recv().await
    }
}

impl Drop for DecodeThread {
    /// Ends the thread after the frame it decodes, if any.
    fn drop(&mut self) {
        self.frames = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::warn!("the decode thread panicked");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };

    use seriousx_core::graphics_without_gpu;

    use super::*;

    fn frame(received_at: Instant) -> EncodedVideoFrame {
        EncodedVideoFrame {
            data: Arc::from(&[0_u8][..]),
            timestamp: 0,
            received_at,
            contiguous: true,
        }
    }

    #[tokio::test]
    async fn each_frame_comes_back_decoded_in_order() {
        let gfx = graphics_without_gpu().await;
        let decoder = RecoveringDecoder::select(&gfx, Some("test-pattern")).unwrap();
        let mut thread = DecodeThread::start(decoder).unwrap();
        let start = Instant::now();
        let arrivals: Vec<Instant> = (0..3)
            .map(|step| start + Duration::from_millis(step))
            .collect();

        for at in &arrivals {
            thread.submit(frame(*at));
        }

        for at in arrivals {
            let outcome = thread.next().await.unwrap();
            assert_eq!(outcome.decoder, "test-pattern");
            match outcome.decoded {
                Ok(Decoded::Picture(picture)) => assert_eq!(picture.received_at, at),
                _ => panic!("no picture"),
            }
        }
    }

    #[tokio::test]
    async fn dropping_it_ends_the_thread_with_frames_still_waiting() {
        let gfx = graphics_without_gpu().await;
        let decoder = RecoveringDecoder::select(&gfx, Some("test-pattern")).unwrap();
        let thread = DecodeThread::start(decoder).unwrap();
        for _ in 0..50 {
            thread.submit(frame(Instant::now()));
        }

        drop(thread);
    }
}
