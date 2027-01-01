# Stack

The client is written in Rust. One crate is selected per layer. Versions were correct on 10 December 2026. Check the current version of each crate before you add it.

| Layer | Crate | Reason |
|---|---|---|
| 2026-12-22 | Changed | Native controller input: `zbus`, for a Bluetooth controller's battery on Linux ([#244](https://github.com/bizzehdee/seriousx/issues/244)). |
| 2026-12-11 | Added | Software video decode: FFmpeg, loaded at run time (T129). |
| 2026-12-11 | Changed | Command line: the binary's own parser in place of `clap` (T127). |
| 2026-12-11 | Changed | Logging: the binary's own log writer in place of `tracing-subscriber` (T126). |
| 2026-12-11 | Changed | Configuration file: `toml_edit` reads the files too, in place of `toml` (T125). |
| Runtime and HTTP | `tokio`, `reqwest` with `rustls` | API calls for sign-in and signalling. |
| Sign-in | Own code in `auth` | The seven requests of the chain, ported from `xal-node`. `xal` is not used: see [the A3 desk check](decisions/a3-xal-desk-check.md). |
| Serialisation | `serde`, `serde_json` | Request and response bodies. |
| Errors | `thiserror` | Error types of each crate. |
| Configuration file | `toml_edit` | Reading and editing the user's `seriousx.toml` and the window-mode state file. See [Data](data.md). |
| Command line | The binary's own parser (`crates/app/src/args.rs`) | Subcommands and options of the `seriousx` binary, read against a table in `cli.rs` that also gives the help (T127, in place of `clap`). |
| Logging | `tracing`, with the binary's own writer (`crates/app/src/logging.rs`) | Structured logs. The writer puts one line per message on standard error, and writes the messages of the client's own crates only (T126, in place of `tracing-subscriber`). |
| Tests | `wiremock` (development only) | A local HTTP server, so that tests run the real request code. |
| Credential storage | `keyring-core`, with `windows-native-keyring-store` and `zbus-secret-service-keyring-store` | Credential Manager on Windows, Secret Service on Linux. The `keyring` crate wraps the same three crates but cannot set the persistence of a Windows credential. |
| Android | `android-native-keyring-store` 2.0.0, `ndk` 0.9.0, `jni` 0.22.4, `winit` with `GameActivity` 4.4.0 | The token store ([desk check](decisions/android-version.md#the-token-store)), MediaCodec, and the calls into Java. All but the first were in the lock file through `winit`. The Java part is built with Gradle 9.9 and the Android Gradle plugin 9.5.3 ([#267](https://github.com/bizzehdee/seriousx/issues/267)). |
| Signalling | Own crate | No maintained Rust crate exists. Port the logic from `xbox-xcloud-player`. |
| Transport (WebRTC) | [`str0m`](https://docs.rs/crate/str0m/latest) | Sans-IO design. No internal threads or queues, so the client controls all timing. Supports data channels with a custom protocol string, opened in-band or with a fixed ID. Pinned at 0.26.0, with default features off and the `aws-lc-rs` feature; see [the desk check](decisions/m3-str0m-desk-check.md). |
| Video decode | [`gpu-video`](https://docs.rs/crate/gpu-video/latest) 0.5.0 | H.264 decode through Vulkan Video. Returns frames as `wgpu` textures in NV12 format. Frames stay in GPU memory. |
| Software video decode | An installed FFmpeg's `avcodec` and `avutil` (4.4 to 9.1), loaded at run time with `libloading` 0.8.9 | H.264 decode on the CPU, pictures in system memory. Neither needed to build nor shipped; offered only where FFmpeg is found (T128, T129). |
| Render | `wgpu` 30 on its Vulkan backend | Required by `gpu-video` 0.5.0, which does not accept `wgpu` 31. Also supports DirectX 12, Metal and OpenGL for future fallbacks. |
| Window | `winit` 0.30 | Standard window crate for `wgpu` and `egui`. The newer 0.31 is a beta, and `egui` 0.38 needs 0.30. |
| UI | `egui` 0.38, with `egui-winit` 0.38 | Sign-in screen, console picker, overlay. Its text is in Open Sans, Regular and SemiBold, under the SIL Open Font License 1.1, built into the program; the overlay's monospace font comes from the system. `egui-winit` turns window events into `egui` input; of its features only `links` is on, to open the sign-in address in the browser. On Windows `arboard` 3.7.0, without its default features, copies the sign-in code as text. On Linux a module of `app` does, with `x11rb` 0.13.2, which `winit` brings ([#299](https://github.com/bizzehdee/seriousx/issues/299)); see the [desk check](decisions/m7-link-and-clipboard-desk-check.md). The overlay uses a monospace font of the system; no font is bundled, as the owner decided. |
| Audio | `opus-pure` 0.2.6, `cpal` 0.18.2 | Opus decode in Rust, without a C library, and audio output on all platforms. `cpal` needs `pkg-config` and the ALSA development files to build on Linux. See the [audio desk check](decisions/m5-audio-desk-check.md). |
| Gamepad | The project's own, `seriousx-controllers-native` | Controllers and rumble on Windows (Windows.Gaming.Input and XInput, through `windows`) and Linux (evdev and hidraw, through `libc`), with SDL's controller database read as data ([record](decisions/m9-controller-layer.md)). `gilrs` 0.11.2 read the controllers until #193 removed it, as the owner decided; SDL3 was the first choice before it, and needs a native library that neither development machine has ([gamepad desk check](decisions/m6-gamepad-desk-check.md)). |
| Native controller input | Windows.Gaming.Input and XInput through `windows` 0.62.2 on Windows; the kernel's evdev through `libc` 0.2.191 on Linux; SDL's controller database as data | The "Native" input system (phase 11): the guide button and the trigger motors, polled every 1 ms on Windows. Both crates were already in the build; the owner approved them as direct dependencies. On Linux, `zbus` 5.19.0, already in the build for keeping the screen awake, asks BlueZ for a Bluetooth controller's battery ([#244](https://github.com/bizzehdee/seriousx/issues/244)). |
| Screen kept awake | The project's own, `seriousx-keep-awake` | The desktop portal's `org.freedesktop.portal.Inhibit`, else `org.freedesktop.ScreenSaver`, through `zbus` 5.19.0 on Linux; power requests through `windows` 0.62.2 on Windows. Both crates were already in the build, `zbus` through the keyring store, with the features it already had; the owner approved the crate on 2026-12-15 ([#203](https://github.com/bizzehdee/seriousx/issues/203)). |
| Terminal of the Windows binary | The project's own, `seriousx-terminal-attach` | `AttachConsole`, `CONOUT$` and `SetStdHandle` through `windows` 0.62.2, already in the build, with the console, file system and security features added; no package added. The owner chose on 2026-12-18 a GUI binary that attaches to its terminal over a second, GUI-only binary, and approved the crate ([#204](https://github.com/bizzehdee/seriousx/issues/204)). |

## Notes

- `gpu-video` was named `vk-video` before. The old crate name is deprecated.
- The `wgpu` device must be requested through `gpu-video` when `gpu-video` is to decode. The application lists the adapters and selects one itself. See [Architecture](architecture.md#backend-selection-and-fallback) and the [desk check](decisions/m4-decode-render-desk-check.md#how-the-device-is-created-and-the-adapter-selected).
- The exact versions and features of `gpu-video`, `wgpu`, `winit` and `egui` are in the [desk check](decisions/m4-decode-render-desk-check.md#versions-that-work-together). The owner approved them on 2026-12-10. Each enters the workspace with the task that first uses it; `wgpu` is in since T48.
- `gpu-video` requires these Vulkan extensions from the GPU driver: `VK_KHR_video_queue`, `VK_KHR_video_maintenance1`, `VK_KHR_video_decode_queue`, `VK_KHR_video_decode_h264`.
- `str0m` was selected for low added delay, not for throughput. A Remote Play stream is small compared with the capacity of every Rust WebRTC library. Keep the transport behind a trait so that the library can be replaced.

## Hosting

Not applicable. The client is a desktop program and has no server component.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2027-01-01 | Changed | UI: on Linux the client copies text itself, with `x11rb` in place of `arboard` (#299). |
| 2026-12-27 | Added | The crates and tools of the Android app ([#267](https://github.com/bizzehdee/seriousx/issues/267)). |
| 2026-12-22 | Changed | UI: Open Sans is built into the program for all text; only the overlay's monospace font still comes from the system ([#221](https://github.com/bizzehdee/seriousx/issues/221)). |
| 2026-12-18 | Added | Terminal of the Windows binary: the project's own crate, on `windows` ([#204](https://github.com/bizzehdee/seriousx/issues/204)). |
| 2026-12-15 | Added | Screen kept awake: the project's own crate, on `zbus` and `windows` ([#203](https://github.com/bizzehdee/seriousx/issues/203)). |
| 2026-12-12 | Changed | Gamepad: the project's own controller input in place of `gilrs`, as the owner decided (#193). |
| 2026-12-11 | Added | Native controller input (T146 to T149). |
| 2026-12-10 | Changed | UI: `egui-winit`'s `links` feature and `arboard` 3.7.0 without its default features, as the owner chose for T124. |
| 2026-12-10 | Changed | UI: `egui-winit` 0.38 without its default features, as the owner approved for phase 8. |
| 2026-12-10 | Changed | Gamepad: `gilrs` in place of SDL3, as the owner decided. |
| 2026-12-10 | Changed | Audio: `opus-pure` in place of `opus`, and `cpal` 0.18.2, as the owner decided. |
| 2026-12-10 | Changed | UI: the overlay's font comes from the system. |
| 2026-12-10 | Changed | The owner approved the decode, render, window and UI crates. `wgpu` is a dependency of `core`. |
| 2026-12-10 | Changed | Decode, render, window and UI: the versions that work together, and how the device is created, from the desk check. |
| 2026-12-10 | Changed | Logging: the `tracing-subscriber` pin, and which messages the binary writes. |
| 2026-12-10 | Changed | Transport: `str0m` 0.26.0 with the `aws-lc-rs` feature, as the owner approved. |
| 2026-12-10 | Changed | Credential storage uses `keyring-core` and the two store crates directly, as the owner decided, so that the Windows credential stays on the machine. |
| 2026-12-10 | Changed | Sign-in uses own code in place of `xal`, and the table gains the crates the owner approved for serialisation, errors, configuration, command line, logging and tests. |
| 2026-12-10 | Created | The crate selected for each layer, taken from the owner's handover. |
