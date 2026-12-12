use crate::{GraphicsContext, Unsupported, VideoDecoder};

/// One way to decode video, which may or may not work on this machine.
///
/// `Send`, so that a recovering decoder can run on a thread of its own
/// (T155).
pub trait DecoderBackend: Send {
    /// The name in the log and in the `--decoder` option.
    fn name(&self) -> &'static str;

    /// A decoder on the shared device, or the reason why this backend
    /// cannot work here.
    fn probe(&self, gfx: &GraphicsContext) -> Result<Box<dyn VideoDecoder>, Unsupported>;
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Instant;

    use super::*;
    use crate::{
        DecodeError, EncodedVideoFrame, FrameData, Nv12Planes, VideoFrame, graphics_without_gpu,
    };

    struct NoHardware;

    impl DecoderBackend for NoHardware {
        fn name(&self) -> &'static str {
            "no-hardware"
        }

        fn probe(&self, _gfx: &GraphicsContext) -> Result<Box<dyn VideoDecoder>, Unsupported> {
            Err(Unsupported::new("this machine has no video decode"))
        }
    }

    struct GreyPictures;

    impl DecoderBackend for GreyPictures {
        fn name(&self) -> &'static str {
            "grey-pictures"
        }

        fn probe(&self, _gfx: &GraphicsContext) -> Result<Box<dyn VideoDecoder>, Unsupported> {
            Ok(Box::new(GreyPictureDecoder { ready: None }))
        }
    }

    struct GreyPictureDecoder {
        ready: Option<VideoFrame>,
    }

    impl VideoDecoder for GreyPictureDecoder {
        fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<(), DecodeError> {
            let planes = Nv12Planes::new((2, 2), vec![128; 4], vec![128; 2])
                .map_err(|refused| DecodeError::Failed(refused.to_string()))?;
            self.ready = Some(VideoFrame {
                data: FrameData::Cpu(planes),
                received_at: frame.received_at,
                decoded_at: Instant::now(),
            });
            Ok(())
        }

        fn next_frame(&mut self) -> Option<VideoFrame> {
            self.ready.take()
        }
    }

    #[tokio::test]
    async fn a_caller_finds_a_decoder_through_the_traits_alone() {
        let gfx = graphics_without_gpu().await;
        let backends: Vec<Box<dyn DecoderBackend>> =
            vec![Box::new(NoHardware), Box::new(GreyPictures)];

        let mut reasons = Vec::new();
        let mut found = None;
        for backend in &backends {
            match backend.probe(&gfx) {
                Ok(decoder) => {
                    found = Some((backend.name(), decoder));
                    break;
                }
                Err(unsupported) => reasons.push((backend.name(), unsupported.reason)),
            }
        }

        assert_eq!(
            reasons,
            vec![("no-hardware", "this machine has no video decode".to_owned())]
        );
        let (name, mut decoder) = found.expect("the second backend works");
        assert_eq!(name, "grey-pictures");

        let received_at = Instant::now();
        let encoded = EncodedVideoFrame {
            data: Arc::from(&[0u8, 0, 0, 1][..]),
            timestamp: 3000,
            received_at,
            contiguous: true,
        };
        assert!(decoder.next_frame().is_none());
        decoder.submit(&encoded).unwrap();
        let frame = decoder.next_frame().expect("one picture for the frame");
        assert_eq!(frame.size(), (2, 2));
        assert_eq!(frame.received_at, received_at);
        assert!(decoder.next_frame().is_none());
    }
}
