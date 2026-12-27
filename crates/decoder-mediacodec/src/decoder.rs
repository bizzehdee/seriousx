//! Android's H.264 decoder, with each picture copied to NV12 in system
//! memory. The copy took 0.2 ms at 1080p in the emulator (#267).

use std::{
    collections::VecDeque,
    mem::MaybeUninit,
    time::{Duration, Instant},
};

use ndk::media::{
    media_codec::{
        DequeuedInputBufferResult, DequeuedOutputBufferInfoResult, MediaCodec, MediaCodecDirection,
        OutputBuffer,
    },
    media_format::MediaFormat,
};
use seriousx_core::{DecodeError, EncodedVideoFrame, FrameData, VideoDecoder, VideoFrame};

use crate::layout::Layout;

const MIME: &str = "video/avc";
/// The size that the decoder is opened for. The stream says its own.
const SIZE: (i32, i32) = (1920, 1080);
/// The largest frame taken, in bytes.
const MAX_FRAME: i32 = 4 * 1024 * 1024;
/// `COLOR_FormatYUV420Flexible`: the decoder's own order of the colours.
const FLEXIBLE: i32 = 0x7F42_0888;
/// How long the decoder may take to have room for a frame. Only the first
/// frames wait, while it starts: 50 ms was too short for a busy emulator.
const INPUT_WAIT: Duration = Duration::from_millis(500);
/// How old a frame may be while its picture is waited for. A later picture
/// is taken with the next frame, or lost to a newer one. It counts from the
/// frame's arrival and not from its turn, so that frames behind a slow
/// decoder wait less, and no queue grows. Two frames' time: on a phone a
/// picture took up to 20 ms, and 14 ms lost one in 15 (#267).
const OUTPUT_LIMIT: Duration = Duration::from_millis(33);
/// The most frames whose pictures are waited for. The oldest are given up,
/// as a frame that could not be decoded has none.
const MAX_WAITING: usize = 32;

/// How the pictures of the present stream lie in the decoder's buffers.
struct Shape {
    layout: Layout,
    /// The picture's first pixel, and its size.
    from: (usize, usize),
    size: (u32, u32),
}

/// The decoder's handle.
struct Codec(MediaCodec);

// SAFETY: the NDK binds a codec to no thread, and `MediaCodecDecoder` alone
// has it and calls it from one thread at a time.
unsafe impl Send for Codec {}

/// An open decoder of the phone.
pub struct MediaCodecDecoder {
    codec: Codec,
    shape: Option<Shape>,
    /// The frames in the decoder: the number of each, and its arrival.
    waiting: VecDeque<(u64, Instant)>,
    next: u64,
    /// At most one picture waits: a newer one replaces it, so no queue
    /// forms.
    ready: Option<VideoFrame>,
}

impl MediaCodecDecoder {
    pub(crate) fn open() -> Result<Self, String> {
        let codec = MediaCodec::from_decoder_type(MIME).ok_or("this phone has no H.264 decoder")?;
        let mut format = MediaFormat::new();
        format.set_str("mime", MIME);
        for (key, value) in [
            ("width", SIZE.0),
            ("height", SIZE.1),
            ("max-input-size", MAX_FRAME),
            ("color-format", FLEXIBLE),
            // Unknown keys are ignored: no picture is held back for another,
            // and the decoder works at once rather than saving power.
            ("low-latency", 1),
            ("priority", 0),
        ] {
            format.set_i32(key, value);
        }
        codec
            .configure(&format, None, MediaCodecDirection::Decoder)
            .and_then(|()| codec.start())
            .map_err(|error| format!("the decoder did not start: {error}"))?;
        tracing::info!(
            name = codec.name().unwrap_or_default(),
            "the phone's decoder is open"
        );
        Ok(Self {
            codec: Codec(codec),
            shape: None,
            waiting: VecDeque::new(),
            next: 0,
            ready: None,
        })
    }

    /// Gives `data` to the decoder.
    fn send(&mut self, data: &[u8], received_at: Instant) -> Result<(), DecodeError> {
        let input = self
            .codec
            .0
            .dequeue_input_buffer(INPUT_WAIT)
            .map_err(failed)?;
        let DequeuedInputBufferResult::Buffer(mut buffer) = input else {
            return Err(DecodeError::KeyframeRequired(
                "the decoder had no room for the frame".to_owned(),
            ));
        };
        let room = buffer.buffer_mut();
        if room.len() < data.len() {
            return Err(DecodeError::Failed("a frame is too large".to_owned()));
        }
        for (to, from) in room.iter_mut().zip(data) {
            *to = MaybeUninit::new(*from);
        }
        // The decoder gives the time back with the picture.
        let number = self.next;
        self.next += 1;
        self.codec
            .0
            .queue_input_buffer(buffer, 0, data.len(), number, 0)
            .map_err(failed)?;
        if self.waiting.len() == MAX_WAITING {
            self.waiting.pop_front();
        }
        self.waiting.push_back((number, received_at));
        Ok(())
    }

    /// Takes every picture that is ready, keeping the newest, and waits a
    /// little for that of the last frame.
    fn receive(&mut self, received_at: Instant) -> Result<(), DecodeError> {
        let until = received_at + OUTPUT_LIMIT;
        while !self.waiting.is_empty() {
            let left = until.saturating_duration_since(Instant::now());
            match self.codec.0.dequeue_output_buffer(left).map_err(failed)? {
                DequeuedOutputBufferInfoResult::Buffer(output) => {
                    let number = u64::try_from(output.info().presentation_time_us()).unwrap_or(0);
                    let mut received_at = None;
                    while self.waiting.front().is_some_and(|(of, _)| *of <= number) {
                        received_at = self.waiting.pop_front().map(|(_, at)| at);
                    }
                    if self.shape.is_none() {
                        self.shape = shape_of(&output.format());
                    }
                    let picture = self.shape.as_ref().and_then(|shape| cut(&output, shape));
                    self.codec
                        .0
                        .release_output_buffer(output, false)
                        .map_err(failed)?;
                    let data = picture.ok_or_else(|| {
                        DecodeError::Failed("the picture's layout is not taken".to_owned())
                    })?;
                    if let Some(received_at) = received_at {
                        self.ready = Some(VideoFrame {
                            data: FrameData::Cpu(data),
                            received_at,
                            decoded_at: Instant::now(),
                        });
                    }
                }
                DequeuedOutputBufferInfoResult::OutputFormatChanged => self.shape = None,
                DequeuedOutputBufferInfoResult::OutputBuffersChanged => {}
                DequeuedOutputBufferInfoResult::TryAgainLater => break,
            }
        }
        Ok(())
    }
}

impl Drop for MediaCodecDecoder {
    fn drop(&mut self) {
        let _ = self.codec.0.stop();
    }
}

fn failed(error: ndk::media_error::MediaError) -> DecodeError {
    DecodeError::Failed(format!("the phone's decoder gave {error}"))
}

/// The picture in `output`.
fn cut(output: &OutputBuffer<'_>, shape: &Shape) -> Option<seriousx_core::Nv12Planes> {
    let from = usize::try_from(output.info().offset()).ok()?;
    let buffer = output.buffer().get(from..)?;
    shape.layout.picture(buffer, shape.from, shape.size)
}

fn shape_of(format: &MediaFormat) -> Option<Shape> {
    let number = |key: &str| {
        let value = format.i32(key)?;
        usize::try_from(value).ok().filter(|value| *value > 0)
    };
    let (width, height) = (number("width")?, number("height")?);
    let (left, top, right, bottom) = match format.rect("crop") {
        Some((left, top, right, bottom)) => (
            usize::try_from(left).ok()?,
            usize::try_from(top).ok()?,
            usize::try_from(right).ok()? + 1,
            usize::try_from(bottom).ok()? + 1,
        ),
        None => (0, 0, width, height),
    };
    let colour = format.i32("color-format").unwrap_or_default();
    let layout = format
        .buffer("image-data")
        .and_then(Layout::of_image_data)
        .unwrap_or_else(|| {
            let stride = number("stride").unwrap_or(width).max(width);
            let rows = number("slice-height").unwrap_or(height).max(height);
            Layout::of_format(colour, stride, rows)
        });
    let size = (
        u32::try_from(right.checked_sub(left)?).ok()?,
        u32::try_from(bottom.checked_sub(top)?).ok()?,
    );
    tracing::info!(?size, colour, ?layout, "the pictures' layout is known");
    Some(Shape {
        layout,
        from: (left, top),
        size,
    })
}

impl VideoDecoder for MediaCodecDecoder {
    fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<(), DecodeError> {
        self.send(&frame.data, frame.received_at)?;
        self.receive(frame.received_at)
    }

    fn next_frame(&mut self) -> Option<VideoFrame> {
        self.ready.take()
    }
}
