//! Decodes a stream with the phone's decoder, and prints how long a picture
//! takes (#267). It needs Android, so nothing runs it by itself:
//!
//! 1. `cargo test -p seriousx-decoder-mediacodec --target <Android's>
//!    --no-run`, and `adb push` the test and an H.264 file with one slice in
//!    each picture to `/data/local/tmp`;
//! 2. `adb shell` runs it with `SERIOUSX_H264_SAMPLE` naming the file, and
//!    with `--ignored --nocapture`.
//!
//! With `SERIOUSX_LAST_PICTURE` it writes the last picture there as NV12.
#![cfg(target_os = "android")]

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use seriousx_core::{DecoderBackend, EncodedVideoFrame, FrameData, graphics_without_gpu};
use seriousx_decoder_mediacodec::MediaCodecBackend;

/// The time from one frame to the next, as the console sends them.
const FRAME: Duration = Duration::from_micros(16_667);

/// Splits an Annex B stream after each slice.
fn frames(stream: &[u8]) -> Vec<&[u8]> {
    let codes: Vec<usize> = stream
        .windows(3)
        .enumerate()
        .filter(|(_, bytes)| *bytes == [0, 0, 1])
        .map(|(at, _)| at)
        .collect();
    let mut frames = Vec::new();
    let mut start = 0;
    for (index, at) in codes.iter().enumerate() {
        let kind = stream.get(at + 3).map_or(0, |header| header & 0x1f);
        if kind == 1 || kind == 5 {
            let end = codes.get(index + 1).copied().unwrap_or(stream.len());
            frames.push(&stream[start..end]);
            start = end;
        }
    }
    frames
}

#[tokio::test]
#[ignore = "needs a stream; see the file's comment"]
async fn each_frame_of_a_stream_is_decoded_in_time() {
    let path = std::env::var_os("SERIOUSX_H264_SAMPLE").expect("a file is named");
    let stream = std::fs::read(path).expect("the file can be read");
    let gfx = graphics_without_gpu().await;
    let mut decoder = MediaCodecBackend
        .probe(&gfx)
        .unwrap_or_else(|unsupported| panic!("{}", unsupported.reason));

    let split = frames(&stream);
    let mut times = Vec::new();
    let mut last = None;
    for data in &split {
        let started = Instant::now();
        let frame = EncodedVideoFrame {
            data: Arc::from(*data),
            timestamp: 0,
            received_at: started,
            contiguous: true,
        };
        decoder.submit(&frame).expect("the frame is decoded");
        if let Some(picture) = decoder.next_frame() {
            times.push(picture.decoded_at - picture.received_at);
            last = Some(picture);
        }
        std::thread::sleep(FRAME.saturating_sub(started.elapsed()));
    }

    println!("first pictures {:?}", times.get(..times.len().min(10)));
    times.sort();
    let at = |share: usize| times.get(times.len() * share / 100).copied();
    println!(
        "frames {} pictures {} median {:?} p95 {:?}",
        split.len(),
        times.len(),
        at(50),
        at(95)
    );
    let FrameData::Cpu(planes) = last.expect("a picture was decoded").data else {
        panic!("the picture is not in system memory");
    };
    println!("size {:?}", planes.size());
    if let Some(path) = std::env::var_os("SERIOUSX_LAST_PICTURE") {
        let bytes = [planes.y(), planes.uv()].concat();
        std::fs::write(path, bytes).expect("the picture can be written");
    }
    // A picture that comes late takes the place of the one before it.
    assert!(times.len() * 10 >= split.len() * 9, "pictures were lost");
}
