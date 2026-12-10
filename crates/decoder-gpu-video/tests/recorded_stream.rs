//! Decodes a recorded stream of a console on a GPU with Vulkan Video.
//!
//! A recording shows the console's screen, so none is in the repository.
//! Name one with `SERIOUSX_H264_SAMPLE`, for example a file that
//! `seriousx record` wrote, and run with `--ignored`.

use std::{sync::Arc, time::Instant};

use seriousx_core::{DecoderBackend, EncodedVideoFrame, FrameData, GraphicsContext};
use seriousx_decoder_gpu_video::{GpuVideoBackend, request_video_device};

const SAMPLE_VARIABLE: &str = "SERIOUSX_H264_SAMPLE";

/// True when a frame holds an IDR slice, from which a decoder can start.
fn is_keyframe(frame: &[u8]) -> bool {
    frame
        .windows(4)
        .any(|w| w[..3] == [0, 0, 1] && w[3] & 0x1f == 5)
}

/// True when a frame carries a sequence parameter set, which can set a new
/// picture size.
fn carries_a_sequence_parameter_set(frame: &[u8]) -> bool {
    frame
        .windows(4)
        .any(|w| w[..3] == [0, 0, 1] && w[3] & 0x1f == 7)
}

/// The picture size of the current sequence.
#[derive(Debug, Default)]
struct PictureSize(Option<(u32, u32)>);

impl PictureSize {
    /// Takes the size of the next picture. `new_sequence` says whether its
    /// frame carried a sequence parameter set.
    fn check(&mut self, new_sequence: bool, size: (u32, u32)) -> Result<(), String> {
        match self.0 {
            Some(current) if !new_sequence && current != size => Err(format!(
                "the size changed from {current:?} to {size:?} without a new sequence"
            )),
            _ => {
                self.0 = Some(size);
                Ok(())
            }
        }
    }
}

/// Splits an Annex B stream after each slice. The console sends one slice
/// in each picture, so each part is one frame as the transport delivers it.
fn frames(stream: &[u8]) -> Vec<&[u8]> {
    let mut nal_starts = Vec::new();
    let mut at = 0;
    while let Some(found) = stream[at..].windows(3).position(|w| w == [0, 0, 1]) {
        let code = at + found;
        let start = if code > 0 && stream[code - 1] == 0 {
            code - 1
        } else {
            code
        };
        nal_starts.push((start, code + 3));
        at = code + 3;
    }
    let mut frames = Vec::new();
    let mut frame_start = 0;
    for (index, &(_, payload)) in nal_starts.iter().enumerate() {
        let nal_type = stream.get(payload).map_or(0, |header| header & 0x1f);
        if nal_type == 1 || nal_type == 5 {
            let end = nal_starts
                .get(index + 1)
                .map_or(stream.len(), |&(next, _)| next);
            frames.push(&stream[frame_start..end]);
            frame_start = end;
        }
    }
    frames
}

async fn graphics_with_video() -> GraphicsContext {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    for adapter in instance.enumerate_adapters(wgpu::Backends::all()).await {
        if let Ok((device, queue)) = request_video_device(&adapter) {
            return GraphicsContext {
                instance,
                adapter,
                device,
                queue,
                surface: None,
            };
        }
    }
    panic!("this test needs a GPU with Vulkan Video");
}

#[test]
fn the_splitter_cuts_after_each_slice() {
    let stream = [
        0, 0, 0, 1, 0x67, 1, // SPS
        0, 0, 0, 1, 0x68, 2, // PPS
        0, 0, 0, 1, 0x65, 3, 3, // IDR slice
        0, 0, 1, 0x41, 4, // slice
        0, 0, 1, 0x41, 5, // slice
    ];

    let split = frames(&stream);

    assert_eq!(split.len(), 3);
    assert_eq!(split[0], &stream[..19]);
    assert_eq!(split[1], &[0, 0, 1, 0x41, 4]);
    assert_eq!(split[2], &[0, 0, 1, 0x41, 5]);
}

#[test]
fn a_frame_with_an_sps_is_told_apart() {
    assert!(carries_a_sequence_parameter_set(&[
        0, 0, 0, 1, 0x67, 1, 0, 0, 1, 0x65, 3
    ]));
    assert!(!carries_a_sequence_parameter_set(&[0, 0, 1, 0x41, 4]));
}

#[test]
fn a_new_sequence_may_change_the_picture_size() {
    // The order a recording of the console showed (bug B5).
    let mut size = PictureSize::default();

    assert_eq!(size.check(true, (2560, 1440)), Ok(()));
    assert_eq!(size.check(false, (2560, 1440)), Ok(()));
    assert_eq!(size.check(true, (1280, 720)), Ok(()));
    assert_eq!(size.check(false, (1280, 720)), Ok(()));
    assert_eq!(size.check(true, (2560, 1440)), Ok(()));
}

#[test]
fn a_frame_of_the_same_sequence_keeps_the_picture_size() {
    let mut size = PictureSize::default();
    size.check(true, (2560, 1440)).unwrap();

    assert!(size.check(false, (1280, 720)).is_err());
}

#[tokio::test]
#[ignore = "needs a GPU with Vulkan Video and a recorded stream; see the file's comment"]
async fn each_frame_of_a_recording_gives_its_picture_at_once() {
    // A recording can miss a frame that the network lost. The decoder then
    // asks for a keyframe, as recovery will, and the test waits for the next
    // one in the file.
    let path = std::env::var_os(SAMPLE_VARIABLE)
        .unwrap_or_else(|| panic!("set {SAMPLE_VARIABLE} to a recorded H.264 file"));
    let stream = std::fs::read(&path).expect("the recording can be read");
    let gfx = graphics_with_video().await;
    let mut decoder = GpuVideoBackend
        .probe(&gfx)
        .expect("the decoder starts on a device made for video");

    let frames = frames(&stream);
    let mut size = PictureSize::default();
    let mut decoded = 0usize;
    let mut keyframe_requests = 0usize;
    let mut awaiting_keyframe = false;
    let started = Instant::now();
    for (index, data) in frames.iter().enumerate() {
        if awaiting_keyframe && !is_keyframe(data) {
            continue;
        }
        awaiting_keyframe = false;
        let received_at = Instant::now();
        let submitted = decoder.submit(&EncodedVideoFrame {
            data: Arc::from(*data),
            timestamp: index as u64 * 1500,
            received_at,
            contiguous: true,
        });
        if let Err(error) = submitted {
            assert!(error.keyframe_required(), "frame {index}: {error}");
            println!("frame {index}: {error}");
            keyframe_requests += 1;
            awaiting_keyframe = true;
            continue;
        }
        let picture = decoder
            .next_frame()
            .unwrap_or_else(|| panic!("frame {index} gave no picture before the next frame"));

        assert!(matches!(picture.data, FrameData::Gpu(_)));
        assert_eq!(picture.received_at, received_at);
        if let Err(problem) = size.check(carries_a_sequence_parameter_set(data), picture.size()) {
            panic!("frame {index}: {problem}");
        }
        decoded += 1;
    }
    gfx.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");

    let elapsed = started.elapsed();
    println!(
        "{decoded} of {} frames of {:?} decoded in {:.2} s, {:.2} ms each; {keyframe_requests} keyframe requests",
        frames.len(),
        size.0.unwrap_or_default(),
        elapsed.as_secs_f64(),
        elapsed.as_secs_f64() * 1000.0 / decoded.max(1) as f64
    );
    assert!(decoded > 0);
}
