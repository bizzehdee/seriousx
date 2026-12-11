//! Decodes a recorded stream of a console with an installed FFmpeg, and
//! prints the time per frame for T128's record.
//!
//! A recording shows the console's screen, so none is in the repository.
//! Name one with `SERIOUSX_H264_SAMPLE`, for example a file that
//! `seriousx record` wrote, and run with `--ignored --nocapture`.

use std::{sync::Arc, time::Duration, time::Instant};

use seriousx_core::{DecoderBackend, EncodedVideoFrame, FrameData, graphics_without_gpu};
use seriousx_decoder_ffmpeg::{FfmpegBackend, installed};

const SAMPLE_VARIABLE: &str = "SERIOUSX_H264_SAMPLE";

/// Splits an Annex B stream after each slice, as the `gpu-video` crate's
/// test does: the console sends one slice in each picture.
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

#[tokio::test]
#[ignore = "needs an installed FFmpeg and a recorded stream; see the file's comment"]
async fn each_frame_of_a_recording_is_decoded_in_time() {
    let path = std::env::var_os(SAMPLE_VARIABLE)
        .unwrap_or_else(|| panic!("set {SAMPLE_VARIABLE} to a recorded H.264 file"));
    assert!(installed(), "this test needs an installed FFmpeg");
    let stream = std::fs::read(&path).expect("the recording can be read");
    let gfx = graphics_without_gpu().await;
    let mut decoder = FfmpegBackend
        .probe(&gfx)
        .unwrap_or_else(|unsupported| panic!("{}", unsupported.reason));

    let split = frames(&stream);
    let (mut pictures, mut keyframe_wanted, mut busy) = (0_usize, 0_usize, Duration::ZERO);
    let mut size = None;
    for data in &split {
        let frame = EncodedVideoFrame {
            data: Arc::from(*data),
            timestamp: 0,
            received_at: Instant::now(),
            contiguous: true,
        };
        let started = Instant::now();
        if decoder.submit(&frame).is_err() {
            keyframe_wanted += 1;
            continue;
        }
        if let Some(picture) = decoder.next_frame() {
            busy += started.elapsed();
            pictures += 1;
            if let FrameData::Cpu(planes) = &picture.data {
                size = Some(planes.size());
            }
        }
    }

    let per_frame = busy.checked_div(u32::try_from(pictures).unwrap_or(u32::MAX));
    println!(
        "frames {} pictures {pictures} keyframe requests {keyframe_wanted} size {size:?} time per picture {per_frame:?}",
        split.len()
    );
    assert!(pictures > 0, "no picture was decoded");
    assert!(
        pictures + keyframe_wanted + 2 >= split.len(),
        "the decoder held pictures back"
    );
}

#[tokio::test]
#[ignore = "needs an installed FFmpeg; run with --ignored"]
async fn an_installed_ffmpeg_opens_its_h264_decoder() {
    assert!(installed(), "no FFmpeg 4.4 to 9.1 was found");
    let gfx = graphics_without_gpu().await;

    let decoder = FfmpegBackend.probe(&gfx);

    assert!(decoder.is_ok(), "{:?}", decoder.err().map(|u| u.reason));
}
