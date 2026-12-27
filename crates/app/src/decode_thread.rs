//! The decoder on a thread of its own, so that the draw thread goes on
//! reading the socket while a frame decodes (T155).

use std::{
    io,
    sync::mpsc::{self as std_mpsc, RecvError, TryRecvError},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use seriousx_core::EncodedVideoFrame;
use seriousx_pipeline::{Decoded, RecoveringDecoder, RecoveryError};
use tokio::sync::mpsc;

use crate::decode_backlog::{DecodeBacklog, Next};

/// How long the thread waits for a picture before it looks for another
/// frame: the most that a frame can wait while the decoder works on others.
const TURN: Duration = Duration::from_millis(2);

/// What the decoder made of one frame, and its name then.
pub(crate) struct Outcome {
    pub(crate) decoded: Result<Decoded, RecoveryError>,
    pub(crate) decoder: &'static str,
}

/// The thread "seriousx decode", which runs a [`RecoveringDecoder`]: frames
/// go in, in order, and what it makes of each comes back, in order. A
/// decoder that gives its pictures later takes frames in the meantime. Frames
/// that wait too long are given up, and a keyframe is asked for (#284). The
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
                let mut backlog = DecodeBacklog::default();
                loop {
                    let ended = loop {
                        match incoming.try_recv() {
                            Ok(frame) => backlog.push(frame),
                            Err(TryRecvError::Empty) => break false,
                            Err(TryRecvError::Disconnected) => break true,
                        }
                    };
                    if ended {
                        break;
                    }
                    let decoded = match backlog.next(Instant::now()) {
                        Next::Decode(frame) => {
                            let started = Instant::now();
                            let decoded = decoder.submit(&frame);
                            crate::play::note_slow_stream_step("decode the frame", started);
                            decoded
                        }
                        Next::AskForKeyframe => Ok(Decoded::KeyframeWanted),
                        Next::Nothing if decoder.is_working() => {
                            let decoded = decoder.wait(TURN);
                            if matches!(decoded, Ok(Decoded::Nothing)) {
                                continue;
                            }
                            decoded
                        }
                        Next::Nothing => match incoming.recv() {
                            Ok(frame) => {
                                backlog.push(frame);
                                continue;
                            }
                            Err(RecvError) => break,
                        },
                    };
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
        collections::VecDeque,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    use seriousx_core::{
        DecodeError, DecoderBackend, FrameData, GraphicsContext, Nv12Planes, Unsupported,
        VideoDecoder, VideoFrame, graphics_without_gpu,
    };

    use super::*;
    use crate::decode_backlog::MOST_BEHIND;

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

    /// Gives each picture some time after its frame, as a phone's decoder.
    struct Later {
        working: VecDeque<Instant>,
        ready: Option<VideoFrame>,
        most_at_once: Arc<AtomicUsize>,
    }

    struct LaterBackend(Arc<AtomicUsize>);

    impl DecoderBackend for LaterBackend {
        fn name(&self) -> &'static str {
            "later"
        }

        fn probe(&self, _gfx: &GraphicsContext) -> Result<Box<dyn VideoDecoder>, Unsupported> {
            Ok(Box::new(Later {
                working: VecDeque::new(),
                ready: None,
                most_at_once: Arc::clone(&self.0),
            }))
        }
    }

    impl VideoDecoder for Later {
        fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<(), DecodeError> {
            self.working.push_back(frame.received_at);
            self.most_at_once
                .fetch_max(self.working.len(), Ordering::Relaxed);
            Ok(())
        }

        fn next_frame(&mut self) -> Option<VideoFrame> {
            self.ready.take()
        }

        fn is_working(&self) -> bool {
            !self.working.is_empty()
        }

        fn wait(&mut self, most: Duration) -> Result<(), DecodeError> {
            std::thread::sleep(most);
            if let Some(received_at) = self.working.pop_front() {
                let planes = Nv12Planes::new((2, 2), vec![16; 4], vec![128; 2]);
                self.ready = Some(VideoFrame {
                    data: FrameData::Cpu(planes.unwrap()),
                    received_at,
                    decoded_at: Instant::now(),
                });
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn a_decoder_at_work_takes_the_next_frames_and_gives_every_picture_in_order() {
        let gfx = graphics_without_gpu().await;
        let most_at_once = Arc::new(AtomicUsize::new(0));
        let backend = LaterBackend(Arc::clone(&most_at_once));
        let decoder = RecoveringDecoder::of_backend(&gfx, Box::new(backend)).unwrap();
        let mut thread = DecodeThread::start(decoder).unwrap();
        let start = Instant::now();
        let arrivals: Vec<Instant> = (0..5)
            .map(|step| start + Duration::from_millis(step))
            .collect();

        for at in &arrivals {
            thread.submit(frame(*at));
        }

        let mut pictures = Vec::new();
        while pictures.len() < arrivals.len() {
            if let Ok(Decoded::Picture(picture)) = thread.next().await.unwrap().decoded {
                pictures.push(picture.received_at);
            }
        }
        assert_eq!(pictures, arrivals);
        assert!(most_at_once.load(Ordering::Relaxed) > 1);
    }

    /// Takes a while for each frame, and gives its picture at once.
    struct Slow(Duration, Option<VideoFrame>);

    struct SlowBackend(Duration);

    impl DecoderBackend for SlowBackend {
        fn name(&self) -> &'static str {
            "slow"
        }

        fn probe(&self, _gfx: &GraphicsContext) -> Result<Box<dyn VideoDecoder>, Unsupported> {
            Ok(Box::new(Slow(self.0, None)))
        }
    }

    impl VideoDecoder for Slow {
        fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<(), DecodeError> {
            std::thread::sleep(self.0);
            let planes = Nv12Planes::new((2, 2), vec![16; 4], vec![128; 2]);
            self.1 = Some(VideoFrame {
                data: FrameData::Cpu(planes.unwrap()),
                received_at: frame.received_at,
                decoded_at: Instant::now(),
            });
            Ok(())
        }

        fn next_frame(&mut self) -> Option<VideoFrame> {
            self.1.take()
        }
    }

    #[tokio::test]
    async fn a_decoder_that_is_too_slow_does_not_fall_behind_without_end() {
        const EACH: Duration = Duration::from_millis(20);
        let gfx = graphics_without_gpu().await;
        let decoder = RecoveringDecoder::of_backend(&gfx, Box::new(SlowBackend(EACH))).unwrap();
        let mut thread = DecodeThread::start(decoder).unwrap();

        // Two frames in the time that one takes, for a second.
        for _ in 0..100 {
            thread.submit(frame(Instant::now()));
            std::thread::sleep(EACH / 2);
        }
        thread.frames = None;

        let (mut wanted, mut longest) = (0, Duration::ZERO);
        while let Some(outcome) = thread.next().await {
            match outcome.decoded.unwrap() {
                Decoded::Picture(picture) => {
                    longest = longest.max(picture.decoded_at - picture.received_at);
                }
                Decoded::KeyframeWanted => wanted += 1,
                Decoded::Nothing => {}
            }
        }
        assert!(wanted > 0, "a keyframe is asked for");
        // One frame can be at the limit when it is taken. A busy computer
        // sleeps longer than it is told.
        assert!(longest < MOST_BEHIND + EACH * 10, "{longest:?} behind");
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
