use seriousx_core::{DecoderBackend, GraphicsContext, Unsupported, VideoDecoder};

use crate::TestPatternDecoder;

/// The backend of the test pattern. It works on every machine, because it
/// uses neither the GPU nor a library.
#[derive(Debug, Clone, Copy, Default)]
pub struct TestPatternBackend;

impl TestPatternBackend {
    pub const NAME: &'static str = "test-pattern";
}

impl DecoderBackend for TestPatternBackend {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn probe(&self, _gfx: &GraphicsContext) -> Result<Box<dyn VideoDecoder>, Unsupported> {
        Ok(Box::new(TestPatternDecoder::new()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Instant;

    use seriousx_core::{EncodedVideoFrame, graphics_without_gpu};

    use super::*;

    #[test]
    fn the_backend_is_named_test_pattern() {
        assert_eq!(TestPatternBackend.name(), "test-pattern");
    }

    #[tokio::test]
    async fn a_probe_gives_a_decoder_that_makes_pictures() {
        let gfx = graphics_without_gpu().await;

        let mut decoder = TestPatternBackend
            .probe(&gfx)
            .expect("the test pattern works on every machine");
        decoder
            .submit(&EncodedVideoFrame {
                data: Arc::from(&[][..]),
                timestamp: 0,
                received_at: Instant::now(),
                contiguous: true,
            })
            .unwrap();

        assert_eq!(decoder.next_frame().unwrap().size(), crate::SIZE);
    }
}
