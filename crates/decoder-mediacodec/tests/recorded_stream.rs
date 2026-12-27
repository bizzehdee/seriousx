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
    ffi::{CStr, c_char, c_int, c_void},
    sync::Arc,
    time::{Duration, Instant},
};

use seriousx_core::{
    DecoderBackend, EncodedVideoFrame, FrameData, VideoDecoder, VideoFrame, graphics_without_gpu,
};
use seriousx_decoder_mediacodec::MediaCodecBackend;

/// The time from one frame to the next, as the console sends them.
const FRAME: Duration = Duration::from_micros(16_667);
/// How long each wait for a picture lasts, as in the client.
const TURN: Duration = Duration::from_millis(2);

unsafe extern "C" {
    fn dlopen(file: *const c_char, flags: c_int) -> *mut c_void;
    fn mallopt(option: c_int, value: c_int) -> c_int;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// Starts the threads on which the system's decoder service answers. Android
/// starts them for an app, but not for a program run from its shell: without
/// them a phone's decoder takes a few frames and gives no picture.
fn listen_to_the_decoder_service() {
    const RTLD_NOW: c_int = 2;
    const LIBRARY: &CStr = c"libbinder_ndk.so";
    const START: &CStr = c"ABinderProcess_startThreadPool";
    // SAFETY: both names end in a zero byte, and the function found takes
    // and gives nothing.
    unsafe {
        let library = dlopen(LIBRARY.as_ptr(), RTLD_NOW);
        assert!(!library.is_null(), "the binder library is there");
        let start = dlsym(library, START.as_ptr());
        assert!(!start.is_null(), "the binder library starts threads");
        std::mem::transmute::<*mut c_void, extern "C" fn()>(start)();
    }
}

/// Lets freed memory be used again, as Android does for an app. Without it
/// each picture gets new memory, which took 4 ms on a phone.
fn keep_freed_memory() {
    const M_DECAY_TIME: c_int = -100;
    // SAFETY: this sets one option of the allocator.
    let set = unsafe { mallopt(M_DECAY_TIME, 1) };
    assert_eq!(set, 1, "the allocator takes the option");
}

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

/// Keeps the picture that is ready, if any, and how long it took.
fn take(decoder: &mut dyn VideoDecoder, times: &mut Vec<Duration>, last: &mut Option<VideoFrame>) {
    if let Some(picture) = decoder.next_frame() {
        times.push(picture.decoded_at - picture.received_at);
        *last = Some(picture);
    }
}

#[tokio::test]
#[ignore = "needs a stream; see the file's comment"]
async fn each_frame_of_a_stream_is_decoded_in_time() {
    listen_to_the_decoder_service();
    keep_freed_memory();
    let path = std::env::var_os("SERIOUSX_H264_SAMPLE").expect("a file is named");
    let stream = std::fs::read(path).expect("the file can be read");
    let gfx = graphics_without_gpu().await;
    let mut decoder = MediaCodecBackend
        .probe(&gfx)
        .unwrap_or_else(|unsupported| panic!("{}", unsupported.reason));

    let split = frames(&stream);
    let mut times = Vec::new();
    let mut last = None;
    let start = Instant::now();
    for (data, due) in split.iter().zip((0..).map(|index| start + FRAME * index)) {
        // As the client's decode thread does: pictures are taken until the
        // next frame arrives.
        while Instant::now() < due {
            if decoder.is_working() {
                decoder.wait(TURN).expect("the decoder goes on");
            } else {
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
            }
            take(decoder.as_mut(), &mut times, &mut last);
        }
        let frame = EncodedVideoFrame {
            data: Arc::from(*data),
            timestamp: 0,
            received_at: due,
            contiguous: true,
        };
        decoder.submit(&frame).expect("the frame is decoded");
        take(decoder.as_mut(), &mut times, &mut last);
    }
    println!("sent in {:?}", start.elapsed());
    while decoder.is_working() {
        decoder.wait(TURN).expect("the decoder goes on");
        take(decoder.as_mut(), &mut times, &mut last);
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
