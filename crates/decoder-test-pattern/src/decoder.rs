use std::time::Instant;

use seriousx_core::{DecodeError, EncodedVideoFrame, FrameData, VideoDecoder, VideoFrame};

use crate::colour_bars;

/// Makes one picture of the pattern for each frame it is given, whatever
/// the frame holds.
#[derive(Debug, Default)]
pub struct TestPatternDecoder {
    pictures_made: u64,
    /// At most one picture waits here. A picture that was not fetched gives
    /// way to the next one, so that no queue forms.
    ready: Option<VideoFrame>,
}

impl TestPatternDecoder {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VideoDecoder for TestPatternDecoder {
    fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<(), DecodeError> {
        let picture = colour_bars::picture(self.pictures_made);
        self.pictures_made = self.pictures_made.wrapping_add(1);
        self.ready = Some(VideoFrame {
            data: FrameData::Cpu(picture),
            received_at: frame.received_at,
            decoded_at: Instant::now(),
        });
        Ok(())
    }

    fn next_frame(&mut self) -> Option<VideoFrame> {
        self.ready.take()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use seriousx_core::Nv12Planes;

    use super::*;

    fn encoded(data: &[u8], received_at: Instant) -> EncodedVideoFrame {
        EncodedVideoFrame {
            data: Arc::from(data),
            timestamp: 0,
            received_at,
            contiguous: true,
        }
    }

    fn planes(frame: VideoFrame) -> Nv12Planes {
        match frame.data {
            FrameData::Cpu(planes) => planes,
            FrameData::Gpu(_) => panic!("the pattern is made in system memory"),
        }
    }

    #[test]
    fn there_is_no_picture_before_a_frame_is_given() {
        assert!(TestPatternDecoder::new().next_frame().is_none());
    }

    #[test]
    fn each_frame_gives_one_picture_of_the_pattern_size() {
        let mut decoder = TestPatternDecoder::new();

        decoder
            .submit(&encoded(&[0, 0, 0, 1, 0x65], Instant::now()))
            .unwrap();
        let frame = decoder.next_frame().expect("one picture for the frame");

        assert_eq!(frame.size(), colour_bars::SIZE);
        assert!(decoder.next_frame().is_none());
    }

    #[test]
    fn the_bytes_of_the_frame_do_not_matter() {
        let now = Instant::now();
        let mut from_nothing = TestPatternDecoder::new();
        let mut from_noise = TestPatternDecoder::new();

        from_nothing.submit(&encoded(&[], now)).unwrap();
        from_noise.submit(&encoded(&[0xff; 64], now)).unwrap();

        assert_eq!(
            planes(from_nothing.next_frame().unwrap()),
            planes(from_noise.next_frame().unwrap())
        );
    }

    #[test]
    fn the_pattern_moves_from_one_picture_to_the_next() {
        let now = Instant::now();
        let mut decoder = TestPatternDecoder::new();

        decoder.submit(&encoded(&[], now)).unwrap();
        let first = planes(decoder.next_frame().unwrap());
        decoder.submit(&encoded(&[], now)).unwrap();
        let second = planes(decoder.next_frame().unwrap());

        assert_eq!(first, colour_bars::picture(0));
        assert_eq!(second, colour_bars::picture(1));
        assert_ne!(first, second);
    }

    #[test]
    fn a_picture_that_was_not_fetched_gives_way_to_the_next_one() {
        let now = Instant::now();
        let mut decoder = TestPatternDecoder::new();

        decoder.submit(&encoded(&[], now)).unwrap();
        decoder.submit(&encoded(&[], now)).unwrap();

        assert_eq!(
            planes(decoder.next_frame().unwrap()),
            colour_bars::picture(1)
        );
        assert!(decoder.next_frame().is_none());
    }

    #[test]
    fn the_picture_carries_the_arrival_time_of_its_frame() {
        let received_at = Instant::now() - Duration::from_millis(5);
        let mut decoder = TestPatternDecoder::new();

        decoder.submit(&encoded(&[], received_at)).unwrap();
        let frame = decoder.next_frame().unwrap();

        assert_eq!(frame.received_at, received_at);
        assert!(frame.decoded_at >= received_at);
    }
}
