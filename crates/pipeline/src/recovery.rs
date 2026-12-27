use std::time::{Duration, Instant};

use seriousx_core::{
    DecodeError, DecoderBackend, EncodedVideoFrame, GraphicsContext, VideoDecoder, VideoFrame,
};

use crate::{
    SelectionError,
    candidates::{self, Candidate},
    selection,
};

/// What one frame gave.
#[derive(Debug)]
#[allow(
    clippy::large_enum_variant,
    reason = "returned once for each frame and used at once; a box would add an allocation for each frame"
)]
pub enum Decoded {
    Picture(VideoFrame),
    /// The decoder took the frame and has no picture yet.
    Nothing,
    /// The decoder can go on only from a keyframe: ask the console for one.
    KeyframeWanted,
}

/// The decoder failed, and neither another candidate nor a new copy of it
/// took its place.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the {decoder} decoder failed and could not be replaced: {reason}")]
pub struct RecoveryError {
    pub decoder: &'static str,
    pub reason: String,
}

/// The selected decoder, and the way back after it fails.
///
/// A decoder that needs a keyframe stays. A decoder that fails is replaced
/// by the next candidate that works, or, when none remains, built again
/// one time. That time counts from the decoder's last picture.
pub struct RecoveringDecoder {
    gfx: GraphicsContext,
    candidates: Vec<Candidate<dyn DecoderBackend>>,
    wanted: Option<String>,
    index: usize,
    decoder: Box<dyn VideoDecoder>,
    built_again: bool,
    /// Failures forced for the recovery test (T97): every so often, and
    /// the arrival time of the frame that fails next.
    forced: Option<Forced>,
}

struct Forced {
    every: Duration,
    next: Option<Instant>,
}

impl RecoveringDecoder {
    /// Selects a decoder as `select_decoder` does.
    pub fn select(gfx: &GraphicsContext, wanted: Option<&str>) -> Result<Self, SelectionError> {
        Self::from_candidates(gfx, candidates::decoders(), wanted)
    }

    /// A decoder of `backend`, with no other to take its place: for the
    /// tests of what drives a decoder.
    pub fn of_backend(
        gfx: &GraphicsContext,
        backend: Box<dyn DecoderBackend>,
    ) -> Result<Self, SelectionError> {
        let only = Candidate {
            backend,
            override_only: false,
        };
        Self::from_candidates(gfx, vec![only], None)
    }

    pub(crate) fn from_candidates(
        gfx: &GraphicsContext,
        candidates: Vec<Candidate<dyn DecoderBackend>>,
        wanted: Option<&str>,
    ) -> Result<Self, SelectionError> {
        let (index, decoder) = selection::select_decoder_from(gfx, &candidates, wanted)?;
        Ok(Self {
            gfx: gfx.clone(),
            candidates,
            wanted: wanted.map(str::to_owned),
            index,
            decoder,
            built_again: false,
            forced: None,
        })
    }

    /// Makes the decoder fail `every` so often, counted by the frames'
    /// arrival from the first picture, as if it could not go on: for the
    /// recovery test of T101. Recovery answers as it does a real failure.
    pub fn forcing_failures(mut self, every: Duration) -> Self {
        tracing::warn!(every_secs = every.as_secs(), "decoder failures are forced");
        self.forced = Some(Forced { every, next: None });
        self
    }

    /// Whether the frame that arrived at `arrived` is the one to fail.
    fn failure_due(&mut self, arrived: Instant) -> bool {
        let Some(forced) = &mut self.forced else {
            return false;
        };
        match forced.next {
            Some(next) if arrived >= next => {
                // From this failure, not from `next`: after a pause in the
                // stream, two failures must not come one frame apart.
                forced.next = Some(arrived + forced.every);
                true
            }
            _ => false,
        }
    }

    /// Starts the forced failures' clock at the first picture.
    fn picture_arrived(&mut self, arrived: Instant) {
        if let Some(forced) = &mut self.forced {
            forced.next.get_or_insert(arrived + forced.every);
        }
    }

    /// The name of the decoder in use.
    pub fn name(&self) -> &'static str {
        self.candidates[self.index].backend.name()
    }

    pub fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<Decoded, RecoveryError> {
        if self.failure_due(frame.received_at) {
            let forced = DecodeError::Failed("forced by --force-decoder-error".to_owned());
            return self.recover(&forced).map(|()| Decoded::KeyframeWanted);
        }
        let taken = self.decoder.submit(frame);
        self.outcome(taken)
    }

    /// Whether the decoder still works on frames it took, so that `wait`
    /// can give their pictures.
    pub fn is_working(&self) -> bool {
        self.decoder.is_working()
    }

    /// The picture of a frame taken earlier, waiting for `most` at the
    /// longest.
    pub fn wait(&mut self, most: Duration) -> Result<Decoded, RecoveryError> {
        let waited = self.decoder.wait(most);
        self.outcome(waited)
    }

    fn outcome(&mut self, done: Result<(), DecodeError>) -> Result<Decoded, RecoveryError> {
        match done {
            Ok(()) => Ok(match self.decoder.next_frame() {
                Some(picture) => {
                    self.built_again = false;
                    self.picture_arrived(picture.received_at);
                    Decoded::Picture(picture)
                }
                None => Decoded::Nothing,
            }),
            Err(error) if error.keyframe_required() => Ok(Decoded::KeyframeWanted),
            Err(error) => self.recover(&error).map(|()| Decoded::KeyframeWanted),
        }
    }

    /// Puts another decoder in place of the one that failed.
    fn recover(&mut self, error: &DecodeError) -> Result<(), RecoveryError> {
        let failed = self.name();
        tracing::warn!(decoder = failed, %error, "the decoder failed");
        let wanted = self.wanted.as_deref();
        for index in self.index + 1..self.candidates.len() {
            let backend = &self.candidates[index].backend;
            if !self.candidates[index].is_tried(backend.name(), wanted) {
                continue;
            }
            match backend.probe(&self.gfx) {
                Ok(decoder) => {
                    tracing::warn!(decoder = backend.name(), "the next decoder took over");
                    self.decoder = decoder;
                    self.index = index;
                    self.built_again = false;
                    return Ok(());
                }
                Err(unsupported) => {
                    tracing::info!(backend = backend.name(), reason = %unsupported, "backend passed over");
                }
            }
        }
        if self.built_again {
            return Err(RecoveryError {
                decoder: failed,
                reason: error.to_string(),
            });
        }
        let decoder = self.candidates[self.index]
            .backend
            .probe(&self.gfx)
            .map_err(|unsupported| RecoveryError {
                decoder: failed,
                reason: unsupported.reason,
            })?;
        tracing::warn!(decoder = failed, "the decoder was built again");
        self.decoder = decoder;
        self.built_again = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::VecDeque,
        sync::{Arc, Mutex},
        time::Instant,
    };

    use seriousx_core::{FrameData, Nv12Planes, Unsupported, graphics_without_gpu};

    use super::*;

    #[derive(Debug, Clone, Copy)]
    enum Step {
        Picture,
        KeyframeRequired,
        Fail,
    }

    /// What one backend does: the steps its decoders take in turn, shared
    /// by every copy, and how many copies were built.
    #[derive(Default)]
    struct Script {
        steps: VecDeque<Step>,
        builds: usize,
        refuses_after: Option<usize>,
    }

    struct Scripted {
        name: &'static str,
        script: Arc<Mutex<Script>>,
    }

    impl DecoderBackend for Scripted {
        fn name(&self) -> &'static str {
            self.name
        }

        fn probe(&self, _gfx: &GraphicsContext) -> Result<Box<dyn VideoDecoder>, Unsupported> {
            let mut script = self.script.lock().unwrap();
            if script
                .refuses_after
                .is_some_and(|limit| script.builds >= limit)
            {
                return Err(Unsupported::new("the device is gone"));
            }
            script.builds += 1;
            Ok(Box::new(ScriptedDecoder {
                script: Arc::clone(&self.script),
                ready: None,
            }))
        }
    }

    struct ScriptedDecoder {
        script: Arc<Mutex<Script>>,
        ready: Option<VideoFrame>,
    }

    impl VideoDecoder for ScriptedDecoder {
        fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<(), DecodeError> {
            let step = self.script.lock().unwrap().steps.pop_front();
            match step {
                Some(Step::Picture) => {
                    let planes = Nv12Planes::new((2, 2), vec![16; 4], vec![128; 2]).unwrap();
                    self.ready = Some(VideoFrame {
                        data: FrameData::Cpu(planes),
                        received_at: frame.received_at,
                        decoded_at: Instant::now(),
                    });
                    Ok(())
                }
                Some(Step::KeyframeRequired) => {
                    Err(DecodeError::KeyframeRequired("a frame was lost".to_owned()))
                }
                Some(Step::Fail) | None => {
                    Err(DecodeError::Failed("the device was lost".to_owned()))
                }
            }
        }

        fn next_frame(&mut self) -> Option<VideoFrame> {
            self.ready.take()
        }
    }

    fn script(steps: &[Step]) -> Arc<Mutex<Script>> {
        Arc::new(Mutex::new(Script {
            steps: steps.iter().copied().collect(),
            ..Script::default()
        }))
    }

    fn candidate(
        name: &'static str,
        script: &Arc<Mutex<Script>>,
        override_only: bool,
    ) -> Candidate<dyn DecoderBackend> {
        Candidate {
            backend: Box::new(Scripted {
                name,
                script: Arc::clone(script),
            }),
            override_only,
        }
    }

    fn frame() -> EncodedVideoFrame {
        EncodedVideoFrame {
            data: Arc::from(&[0u8, 0, 1][..]),
            timestamp: 0,
            received_at: Instant::now(),
            contiguous: true,
        }
    }

    /// Submits one frame for each expected outcome, and names each outcome
    /// as a word, so that a mismatch is easy to read.
    fn run(decoder: &mut RecoveringDecoder, frames: usize) -> Vec<String> {
        (0..frames)
            .map(|_| match decoder.submit(&frame()) {
                Ok(Decoded::Picture(_)) => format!("picture from {}", decoder.name()),
                Ok(Decoded::Nothing) => "nothing".to_owned(),
                Ok(Decoded::KeyframeWanted) => format!("keyframe for {}", decoder.name()),
                Err(error) => error.to_string(),
            })
            .collect()
    }

    fn builds(script: &Arc<Mutex<Script>>) -> usize {
        script.lock().unwrap().builds
    }

    #[tokio::test]
    async fn a_decoder_that_needs_a_keyframe_stays() {
        let gfx = graphics_without_gpu().await;
        let only = script(&[Step::KeyframeRequired, Step::Picture]);
        let mut decoder =
            RecoveringDecoder::from_candidates(&gfx, vec![candidate("a", &only, false)], None)
                .unwrap();

        assert_eq!(run(&mut decoder, 2), ["keyframe for a", "picture from a"]);
        assert_eq!(builds(&only), 1);
    }

    #[tokio::test]
    async fn a_failed_decoder_gives_way_to_the_next_candidate() {
        let gfx = graphics_without_gpu().await;
        let first = script(&[Step::Fail]);
        let second = script(&[Step::Picture]);
        let candidates = vec![
            candidate("a", &first, false),
            candidate("b", &second, false),
        ];
        let mut decoder = RecoveringDecoder::from_candidates(&gfx, candidates, None).unwrap();

        assert_eq!(run(&mut decoder, 2), ["keyframe for b", "picture from b"]);
        assert_eq!((builds(&first), builds(&second)), (1, 1));
    }

    #[tokio::test]
    async fn without_a_next_candidate_the_same_decoder_is_built_again() {
        let gfx = graphics_without_gpu().await;
        let only = script(&[Step::Fail, Step::Picture]);
        let mut decoder =
            RecoveringDecoder::from_candidates(&gfx, vec![candidate("a", &only, false)], None)
                .unwrap();

        assert_eq!(run(&mut decoder, 2), ["keyframe for a", "picture from a"]);
        assert_eq!(builds(&only), 2);
    }

    #[tokio::test]
    async fn a_second_failure_before_a_picture_ends_recovery_with_the_reason() {
        let gfx = graphics_without_gpu().await;
        let only = script(&[Step::Fail, Step::Fail]);
        let mut decoder =
            RecoveringDecoder::from_candidates(&gfx, vec![candidate("a", &only, false)], None)
                .unwrap();

        assert_eq!(
            run(&mut decoder, 2),
            [
                "keyframe for a",
                "the a decoder failed and could not be replaced: the decoder failed: the device was lost"
            ]
        );
    }

    #[tokio::test]
    async fn a_picture_between_two_failures_allows_another_rebuild() {
        let gfx = graphics_without_gpu().await;
        let only = script(&[Step::Fail, Step::Picture, Step::Fail, Step::Picture]);
        let mut decoder =
            RecoveringDecoder::from_candidates(&gfx, vec![candidate("a", &only, false)], None)
                .unwrap();

        assert_eq!(
            run(&mut decoder, 4),
            [
                "keyframe for a",
                "picture from a",
                "keyframe for a",
                "picture from a"
            ]
        );
        assert_eq!(builds(&only), 3);
    }

    #[tokio::test]
    async fn a_backend_for_overrides_only_is_not_taken_without_an_override() {
        let gfx = graphics_without_gpu().await;
        let real = script(&[Step::Fail, Step::Picture]);
        let pattern = script(&[Step::Picture]);
        let candidates = vec![
            candidate("a", &real, false),
            candidate("pattern", &pattern, true),
        ];
        let mut decoder = RecoveringDecoder::from_candidates(&gfx, candidates, None).unwrap();

        assert_eq!(run(&mut decoder, 2), ["keyframe for a", "picture from a"]);
        assert_eq!(builds(&pattern), 0);
    }

    #[tokio::test]
    async fn a_decoder_that_cannot_be_built_again_ends_recovery_with_the_reason() {
        let gfx = graphics_without_gpu().await;
        let only = script(&[Step::Fail]);
        only.lock().unwrap().refuses_after = Some(1);
        let mut decoder =
            RecoveringDecoder::from_candidates(&gfx, vec![candidate("a", &only, false)], None)
                .unwrap();

        assert_eq!(
            run(&mut decoder, 1),
            ["the a decoder failed and could not be replaced: the device is gone"]
        );
    }

    /// Submits a frame that arrived at each of `seconds` after `start`, and
    /// names each outcome as `run` does.
    fn run_at(decoder: &mut RecoveringDecoder, start: Instant, seconds: &[u64]) -> Vec<String> {
        seconds
            .iter()
            .map(|&second| {
                let frame = EncodedVideoFrame {
                    received_at: start + Duration::from_secs(second),
                    ..frame()
                };
                match decoder.submit(&frame) {
                    Ok(Decoded::Picture(_)) => format!("picture from {}", decoder.name()),
                    Ok(Decoded::Nothing) => "nothing".to_owned(),
                    Ok(Decoded::KeyframeWanted) => format!("keyframe for {}", decoder.name()),
                    Err(error) => error.to_string(),
                }
            })
            .collect()
    }

    #[tokio::test]
    async fn forced_failures_come_every_so_often_from_the_first_picture_and_recover() {
        let gfx = graphics_without_gpu().await;
        let first = script(&[Step::Picture; 8]);
        let second = script(&[Step::Picture; 8]);
        let candidates = vec![
            candidate("a", &first, false),
            candidate("b", &second, false),
        ];
        let mut decoder = RecoveringDecoder::from_candidates(&gfx, candidates, None)
            .unwrap()
            .forcing_failures(Duration::from_secs(5));
        let start = Instant::now();

        let outcomes = run_at(&mut decoder, start, &[0, 4, 5, 6, 9, 11, 12]);

        assert_eq!(
            outcomes,
            [
                "picture from a",
                "picture from a",
                // 5 seconds after the first picture: the next decoder.
                "keyframe for b",
                "picture from b",
                "picture from b",
                // 5 seconds after that failure: none is left, so b is
                // built again.
                "keyframe for b",
                "picture from b",
            ]
        );
        assert_eq!((builds(&first), builds(&second)), (1, 2));
    }

    #[tokio::test]
    async fn after_a_pause_one_failure_is_forced_and_the_next_waits_its_time() {
        let gfx = graphics_without_gpu().await;
        let only = script(&[Step::Picture; 8]);
        let mut decoder =
            RecoveringDecoder::from_candidates(&gfx, vec![candidate("a", &only, false)], None)
                .unwrap()
                .forcing_failures(Duration::from_secs(5));
        let start = Instant::now();

        // The stream pauses from 1 to 30 seconds.
        let outcomes = run_at(&mut decoder, start, &[0, 1, 30, 31, 34, 35]);

        assert_eq!(
            outcomes,
            [
                "picture from a",
                "picture from a",
                "keyframe for a",
                "picture from a",
                "picture from a",
                "keyframe for a",
            ]
        );
    }

    #[tokio::test]
    async fn without_the_option_no_failure_is_forced() {
        let gfx = graphics_without_gpu().await;
        let only = script(&[Step::Picture; 3]);
        let mut decoder =
            RecoveringDecoder::from_candidates(&gfx, vec![candidate("a", &only, false)], None)
                .unwrap();

        let outcomes = run_at(&mut decoder, Instant::now(), &[0, 60, 600]);

        assert_eq!(outcomes, ["picture from a"; 3]);
    }
}
