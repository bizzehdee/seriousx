//! Decodes with Windows' own decoder (#283). The first test runs wherever
//! Media Foundation is, with a small synthetic stream. The second prints how
//! long a picture takes, and needs a larger one:
//!
//! `SERIOUSX_H264_SAMPLE=<file> cargo test -p
//! seriousx-decoder-media-foundation --release -- --ignored --nocapture`
//!
//! The file has one slice in each picture, as `seriousx record` writes it.
#![cfg(windows)]

use std::{
    io::Write,
    sync::Arc,
    time::{Duration, Instant},
};

use seriousx_core::{
    DecoderBackend, EncodedVideoFrame, FrameData, VideoDecoder, VideoFrame, graphics_without_gpu,
};
use seriousx_decoder_media_foundation::{MediaFoundationBackend, installed};

/// FFmpeg's test picture, whose 180 rows are coded as 192.
const SMALL: &[u8] = include_bytes!("fixtures/testsrc-320x180.h264");
/// The time from one frame to the next, as the console sends them.
const FRAME: Duration = Duration::from_micros(16_667);
/// How long each wait for a picture lasts, as in the client.
const TURN: Duration = Duration::from_millis(2);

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

async fn open() -> Box<dyn VideoDecoder> {
    MediaFoundationBackend
        .probe(&graphics_without_gpu().await)
        .unwrap_or_else(|unsupported| panic!("{}", unsupported.reason))
}

fn submit(decoder: &mut dyn VideoDecoder, data: &[u8]) -> Option<VideoFrame> {
    let frame = EncodedVideoFrame {
        data: Arc::from(data),
        timestamp: 0,
        received_at: Instant::now(),
        contiguous: true,
    };
    decoder.submit(&frame).expect("the frame is decoded");
    let mut picture = decoder.next_frame();
    while picture.is_none() && decoder.is_working() {
        decoder.wait(TURN).expect("the decoder goes on");
        picture = decoder.next_frame();
    }
    picture
}

#[tokio::test]
async fn each_frame_gives_its_picture_before_the_next_on_another_thread() {
    if !installed() {
        // Written past the test's capture, which hides what a passed test
        // prints.
        let _ = writeln!(
            std::io::stderr(),
            "NOT TESTED: this Windows has no Media Foundation"
        );
        return;
    }
    let mut decoder = open().await;

    // The client decodes on a thread that did not open the decoder.
    let pictures: Vec<_> = std::thread::spawn(move || {
        frames(SMALL)
            .into_iter()
            .map(|data| submit(decoder.as_mut(), data))
            .collect()
    })
    .join()
    .expect("the decoder works on another thread");

    let late = pictures.iter().filter(|picture| picture.is_none()).count();
    assert_eq!(
        late,
        0,
        "of {} frames, some gave no picture",
        pictures.len()
    );
    for picture in pictures.into_iter().flatten() {
        let FrameData::Cpu(planes) = picture.data else {
            panic!("the picture is not in memory");
        };
        assert_eq!(planes.size(), (320, 180));
        // The test picture has bars of colour, so neither plane is even.
        let varied = |plane: &[u8]| plane.iter().any(|value| *value != plane[0]);
        assert!(varied(planes.y()) && varied(planes.uv()));
    }
}

#[tokio::test]
#[ignore = "needs a stream; see the file's comment"]
async fn each_frame_of_a_stream_is_decoded_in_time() {
    let path = std::env::var_os("SERIOUSX_H264_SAMPLE").expect("a file is named");
    let stream = std::fs::read(path).expect("the file can be read");
    let mut decoder = open().await;

    let split = frames(&stream);
    let (mut times, mut size) = (Vec::new(), None);
    let start = Instant::now();
    for (data, due) in split.iter().zip((0..).map(|index| start + FRAME * index)) {
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        if let Some(picture) = submit(decoder.as_mut(), data) {
            times.push(picture.decoded_at - picture.received_at);
            if let FrameData::Cpu(planes) = &picture.data {
                size = Some(planes.size());
            }
        }
    }

    println!("first pictures {:?}", times.get(..times.len().min(10)));
    times.sort();
    let at = |share: usize| times.get(times.len() * share / 100).copied();
    println!(
        "frames {} pictures {} size {size:?} median {:?} p95 {:?}",
        split.len(),
        times.len(),
        at(50),
        at(95)
    );
    assert!(times.len() * 10 >= split.len() * 9, "pictures were lost");
}
