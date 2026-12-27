# Architecture

## Workspace layout

The project is one Cargo workspace at the repository root. Each backend is its own crate behind a Cargo feature.

```
Cargo.toml
NOTICE                      attribution for ported code
docs/decisions/             one short file per verified assumption
packaging/                  scripts and files that build the packages, per system
crates/
  core/                     traits, VideoFrame, errors
  auth/                     device code flow, token chain, credential store
  signalling/               console list, session start, SDP and ICE exchange
  transport/                WebRTC, frame assembly, data channels
  input/                    gamepad state, input packets, rumble
  controllers-native/       the own controller input on each system's interfaces
  process-figures/          each thread's processor time and the memory, from the system
  keep-awake/               keeps the screen on and idle sleep off during a session
  desktop-notifications/    shows a line as a notification of the desktop
  game-shortcuts/           the menu entry or desktop icon that starts one game
  file-actions/             opens a file, shows it in its folder, moves it to the bin
  android-host/             what goes between the client and its Android activity
  terminal-attach/          the Windows GUI binary's standard handles, from the terminal it starts in
  audio/                    Opus decode, audio output
  pipeline/                 backend selection, fallback, keyframe recovery
  decoder-gpu-video/        first decoder backend
  decoder-ffmpeg/            FFmpeg's decoder, loaded at run time when installed
  decoder-mediacodec/       Android's own H.264 decoder
  decoder-media-foundation/ Windows' own H.264 decoder
  decoder-test-pattern/     generates NV12 frames in system memory
  renderer-wgpu/            first renderer backend
  app/                      window, UI, wiring
  android/                  the library that the Android app loads: only its entry point
```

Each package is named `seriousx-<directory>`, for example `seriousx-core`. The `app` package builds the binary `seriousx`.

## Dependency rules

1. `core` contains no platform-specific code and no backend dependency. `wgpu` is not a backend in this rule: it is the graphics interface that every decoder and renderer shares, and `core` names its types, as the owner decided.
2. A backend crate depends on `core` only.
3. `pipeline` is the only crate that knows the list of backends.
4. `app` contains no sign-in logic and no decoder logic. It displays state and forwards user actions.
5. Unsafe code is allowed only inside backend crates.
6. `input` is the only crate that knows the controller backend, `controllers-native`, a backend crate that depends on no project crate and gives plain readings (T146; `gilrs`, the other backend, was removed in #193).
7. `process-figures` is a backend crate that depends on no project crate. It reads the process's own threads and memory from the system, for `app`'s measuring (T153).
8. `keep-awake` is a backend crate that depends on no project crate. It asks the system to keep the screen on and the computer from sleeping when idle, while `app` runs a session ([#203](https://github.com/bizzehdee/seriousx/issues/203)).
9. `terminal-attach` is a backend crate that depends on no project crate. On Windows, where `seriousx.exe` is a GUI program, it points the binary's standard output and standard error at the terminal it was started from, and keeps standard input off that terminal ([#204](https://github.com/bizzehdee/seriousx/issues/204)). Elsewhere it does nothing.
10. `game-shortcuts` is a backend crate that depends on no project crate. It makes, finds and removes the menu entry or desktop icon that starts one game ([#257](https://github.com/bizzehdee/seriousx/issues/257)). `app` gives it the game and the icon.
11. `desktop-notifications` is a backend crate that depends on no project crate. It shows a line as a notification of the desktop, from a thread of its own ([#258](https://github.com/bizzehdee/seriousx/issues/258)). `app` decides when, and what it says.
12. `file-actions` is a backend crate that depends on no project crate. It opens a file in the system's program, shows it in its folder, and moves it to the bin ([#261](https://github.com/bizzehdee/seriousx/issues/261)). On Linux it asks the file manager and the desktop portal over D-Bus, and else runs `xdg-open` and `gio`; on Windows it calls the shell.
13. `android-host` is a backend crate that depends on no project crate. On Android it holds the calls between Rust and the Java activity in `packaging/android` ([#267](https://github.com/bizzehdee/seriousx/issues/267)): the controllers and their rumble, the clipboard, links, files, the keyboard, and the screen kept on. Android gives these only to the activity, so there `controllers-native`, `keep-awake` and `file-actions` depend on it, as an exception to rules 6, 8 and 12. It is empty on other systems.
14. `android` holds only the entry point that Android calls, which needs an unsafe attribute. `app` has all the rest, and what differs on a phone goes through its module `phone`.

A future backend is one new crate plus one new entry in the candidate list in `pipeline`.

## Data path during a stream

1. `transport` receives packets and assembles one complete H.264 frame.
2. `transport` gives the frame and its timestamp to the active decoder.
3. The decoder returns a `VideoFrame`.
4. The renderer presents the `VideoFrame` immediately.
5. `input` reads the gamepad and sends each change on the input data channel immediately.

Steps 1 to 4 should run without a queue between them. Each queue adds delay.

With the `ffmpeg` decoder, step 3 runs on a thread of its own, "seriousx decode" ([T155](https://github.com/bizzehdee/seriousx/issues/155)): the draw thread hands it each frame, goes on reading the socket, and shows each picture as it comes back. The hand-off holds a frame only while the decoder is still busy with an earlier one, when before the frame waited in the socket. The GPU decoders take a fraction of a millisecond a frame and stay on the draw thread.

## Threads of the UI

The window thread handles `winit`'s events. The draw thread owns the window's GPU surface from the moment the window opens: it draws every screen with `egui`, and during a stream the video and the overlay, so steps 3 and 4 above stay on one thread, apart from FFmpeg's decoding (see the data path). The window thread turns `winit`'s events into `egui` input with `egui-winit` and sends them to the draw thread. See the [UI decision record](decisions/m7-ui-structure.md).

A decoder can say that it still works on frames it took (`VideoDecoder::is_working`). The decode thread then gives it the next frames as they arrive, and takes its pictures in between (`wait`), so that a decoder with a long delay still keeps up with the stream ([#272](https://github.com/bizzehdee/seriousx/issues/272)). Android's does. Every other decoder has its picture ready when `submit` returns. The Windows decoder works so too, with at most four pictures on the GPU at once. Frames that have waited more than 250 ms for the thread are given up, and the thread asks for a keyframe until one comes ([#284](https://github.com/bizzehdee/seriousx/issues/284)).

On Android the system takes the window's surface away when the app leaves the screen, and gives another when it comes back ([#267](https://github.com/bizzehdee/seriousx/issues/267)). So `GraphicsContext` has a `WindowSurface`, which the window thread changes and the renderer holds while it draws. A change waits for the frame being drawn. Without a surface the renderer draws nothing, and it configures a new one before its next frame.

### Several accounts

The window runs the screens of one account in one call of `run_screens`, with its token manager, its clients and its lists ([#286](https://github.com/bizzehdee/seriousx/issues/286)). A switch ends that call and starts it again with another account. So no answer that was asked for with one account can reach the screens or the files of another. `accounts.rs` holds the list and the places of each account's sign-in and files.

## Core interfaces

Two rules make backends replaceable: every decoder takes the same input, and every renderer accepts one common frame format.

```rust
pub enum FrameData {
    /// Common format. Every renderer must accept it.
    Cpu(Nv12Planes),
    /// Zero-copy. Valid only when decoder and renderer share one GPU device.
    Gpu(GpuTexture),
    // Future: DmaBuf, D3D11Texture, IoSurface
}

pub struct VideoFrame {
    pub data: FrameData, // the data knows the picture size
    pub received_at: Instant, // last packet of the frame arrived
    pub decoded_at: Instant,  // decoder finished
}

pub trait VideoDecoder {
    /// `h264_frame` is one complete frame in Annex B format.
    fn submit(&mut self, h264_frame: &[u8], timestamp: u64) -> Result<(), DecodeError>;
    fn next_frame(&mut self) -> Option<VideoFrame>;
}

pub trait Renderer {
    fn accepts_gpu_frames(&self) -> bool;
    /// Draws the frame, then `over` on top of it.
    fn present(&mut self, frame: VideoFrame, over: &mut dyn OverPainter) -> Result<(), RenderError>;
    /// Draws black, then `over`: a window with no video.
    fn redraw(&mut self, over: &mut dyn OverPainter) -> Result<(), RenderError>;
    fn target_format(&self) -> wgpu::TextureFormat;
    fn resize(&mut self, size: (u32, u32));
    /// Measuring only (T153, T155): starts measuring each frame, takes what
    /// was measured (GPU time, the present's steps, when the GPU finished),
    /// and reads the device's GPU memory. All do nothing by default.
    fn measure(&mut self) {}
    fn take_measures(&mut self) -> RendererMeasures { RendererMeasures::default() }
    fn gpu_memory(&self) -> Option<u64> { None }
}

/// The paint hook: `app` paints its UI into the renderer's frame.
pub trait OverPainter {
    /// Records into `target.encoder`; gives the command buffers to submit first.
    fn paint(&mut self, target: PaintTarget<'_>) -> Vec<wgpu::CommandBuffer>;
}

pub trait DecoderBackend {
    fn name(&self) -> &'static str;
    /// Returns a decoder, or `Unsupported` with a reason for the log.
    fn probe(&self, gfx: &GraphicsContext) -> Result<Box<dyn VideoDecoder>, Unsupported>;
}

pub trait RendererBackend {
    fn name(&self) -> &'static str;
    fn probe(&self, gfx: &GraphicsContext) -> Result<Box<dyn Renderer>, Unsupported>;
}

pub trait Transport {
    fn create_offer(&mut self) -> Result<String, TransportError>;
    fn local_candidates(&self) -> Vec<IceCandidate>;
    fn accept_answer(&mut self, sdp: &str) -> Result<(), TransportError>;
    fn add_remote_candidate(&mut self, candidate: &IceCandidate) -> Result<(), TransportError>;
    /// Drives the network until one event exists. Safe to drop before it completes.
    fn next_event(&mut self) -> impl Future<Output = Result<TransportEvent, TransportError>>;
    fn send(&mut self, channel: Channel, data: &[u8]) -> Result<(), TransportError>;
    fn request_keyframe(&mut self) -> Result<(), TransportError>;
}
```

This outline shows intent. The agent may adjust names and signatures. The rules below are fixed.

1. No decoder reads network packets. The transport assembles frames.
2. Every renderer accepts `FrameData::Cpu`. So any decoder works with any renderer.
3. `FrameData::Gpu` is an optimisation. The renderer uses it only when `accepts_gpu_frames` is true.
4. Every frame carries both timestamps. The overlay uses them to show the delay per stage. The same measurement compares all backends.
5. A decoder error must report whether a new keyframe is required.
6. Define a matching trait for the transport, so that `str0m` can be replaced. The trait is `Transport` in `core`. It keeps no queue towards its caller: `next_event` returns a frame as an `EncodedVideoFrame` as soon as its last packet is in, and the caller hands it to the decoder.

## Test-pattern decoder

Build `decoder-test-pattern` in the first version. It ignores its input and returns moving NV12 frames in system memory. It needs no extra library.

- It proves that the renderer handles `FrameData::Cpu`.
- It proves that backend selection and the manual override work.
- It lets the agent test the renderer without a console.

## Backend selection and fallback

The `pipeline` crate selects one decoder and one renderer at startup. Version 1 has one real pair, but the selection code must be complete.

### Who owns the GPU device

The `wgpu` device must be requested through `gpu-video` when `gpu-video` is to decode. A fallback decoder has no such need. So no crate may assume who owns the device. `pipeline` creates a `GraphicsContext` first and passes it to every backend.

### Startup order

1. List the adapters. Take the first one that reports H.264 decode through `gpu-video` and can present to the window, and request its device through `gpu-video`. Success gives Vulkan with video decode.
2. If step 1 fails, create a plain `wgpu` device on any available backend.
3. Call `probe` on each decoder backend in the candidate order. Use the first one that succeeds.
4. Call `probe` on each renderer backend in the candidate order. Use the first one that succeeds.
5. Write the selected pair and every `Unsupported` reason to the log.

### Candidate order in version 1

| Order | Decoder | Renderer |
|---|---|---|
| 2026-12-26 | Added | Workspace layout and dependency rule 12: the `file-actions` backend crate ([#261](https://github.com/bizzehdee/seriousx/issues/261)). |
| 2026-12-26 | Added | Workspace layout and dependency rule 11: the `desktop-notifications` backend crate ([#258](https://github.com/bizzehdee/seriousx/issues/258)). |
| 2026-12-26 | Added | Workspace layout and dependency rule 10: the `game-shortcuts` backend crate ([#257](https://github.com/bizzehdee/seriousx/issues/257)). |
| 2026-12-11 | Changed | Workspace layout: the `decoder-ffmpeg` crate (T129). |
| 2026-12-11 | Changed | Workspace layout: the `packaging/` folder (T89). |
| 1 | `decoder-gpu-video` | `renderer-wgpu` |
| 2 | `decoder-test-pattern` (only when selected by override) | `renderer-wgpu` |

### Manual override

Provide `--decoder=<name>` and `--renderer=<name>` options. They are required to test a fallback on hardware that supports the default.

### Recovery during a stream

1. A decoder returns an error.
2. `pipeline` destroys that decoder.
3. `pipeline` builds the next candidate. If no candidate remains, it rebuilds the same decoder one time.
4. `pipeline` asks the console for a new keyframe through the transport.
5. If recovery fails, the client ends the session and shows the reason.

The keyframe request path must exist in version 1, even with one decoder.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-28 | Added | How the window keeps the accounts apart (#286). |
| 2026-12-27 | Changed | Frames that wait too long for the decode thread are given up, and the Windows decoder overlaps its work (#284). |
| 2026-12-27 | Changed | Workspace layout: the `decoder-media-foundation` crate (#283). |
| 2026-12-27 | Changed | A decoder can take frames while it works on others ([#272](https://github.com/bizzehdee/seriousx/issues/272)). |
| 2026-12-27 | Added | The Android crates, dependency rules 13 and 14, and a window surface that can go and come back ([#267](https://github.com/bizzehdee/seriousx/issues/267)). |
| 2026-12-18 | Added | Workspace layout and dependency rule 9: the `terminal-attach` backend crate ([#204](https://github.com/bizzehdee/seriousx/issues/204)). |
| 2026-12-15 | Added | Workspace layout and dependency rule 8: the `keep-awake` backend crate ([#203](https://github.com/bizzehdee/seriousx/issues/203)). |
| 2026-12-12 | Changed | Data path during a stream: the `ffmpeg` decoder runs on a thread of its own ([T155](https://github.com/bizzehdee/seriousx/issues/155)). |
| 2026-12-12 | Changed | Core interfaces: `Renderer::measure`, `take_measures` and `gpu_memory` replace `measure_gpu` and `take_gpu_times` (T155). |
| 2026-12-12 | Added | Core interfaces: `Renderer::measure_gpu` and `take_gpu_times`, for each frame's GPU time when measuring (T153). |
| 2026-12-12 | Added | Workspace layout and dependency rule 7: the `process-figures` backend crate (T153). Rule 6's number, lost in an earlier change, is restored. |
| 2026-12-12 | Changed | Dependency rules: `input` has one controller backend, `controllers-native`; `gilrs` is removed (#193). |
| 2026-12-11 | Changed | Workspace layout and dependency rules: the `controllers-native` crate, and `input` choosing the controller backend (T146). |
| 2026-12-10 | Changed | Core interfaces: `Renderer` takes an `OverPainter`, has `redraw` and `target_format`, and no longer `set_overlay`; the overlay is part of `app`'s UI. |
| 2026-12-10 | Added | Threads of the UI: the draw thread draws every screen, as the owner decided for phase 8. |
| 2026-12-10 | Changed | Core interfaces: `Renderer::set_overlay`, the text drawn over the video. |
| 2026-12-10 | Changed | Rule 1 allows `wgpu` types in `core`, as the owner decided. A frame takes its size from its data. Device creation follows `gpu-video` 0.5.0. |
| 2026-12-10 | Changed | Dependency rule 6: `signalling` depends on `core` for the candidate type. |
| 2026-12-10 | Changed | Core interfaces: the `Transport` trait. |
| 2026-12-10 | Added | Dependency rule 6: `signalling` depends on `auth`, as the owner decided. |
| 2026-12-10 | Created | Workspace layout, dependency rules, core interfaces and backend selection from the owner's handover, with packages named `seriousx-<directory>`. |
