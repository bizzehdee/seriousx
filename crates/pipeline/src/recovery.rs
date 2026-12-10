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
}

impl RecoveringDecoder {
    /// Selects a decoder as `select_decoder` does.
    pub fn select(gfx: &GraphicsContext, wanted: Option<&str>) -> Result<Self, SelectionError> {
        Self::from_candidates(gfx, candidates::decoders(), wanted)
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
        })
    }

    /// The name of the decoder in use.
    pub fn name(&self) -> &'static str {
        self.candidates[self.index].backend.name()
    }

    pub fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<Decoded, RecoveryError> {
        match self.decoder.submit(frame) {
            Ok(()) => Ok(match self.decoder.next_frame() {
                Some(picture) => {
                    self.built_again = false;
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
}
