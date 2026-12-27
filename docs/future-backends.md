# Future backends and platforms

None of this work is part of version 1, except the software H.264 decoder and the software renderer, which version 1 has so that the user can force them (T128 to T131 in [Phase 10](https://github.com/bizzehdee/seriousx/milestone/10)). The version 1 design must allow each item as a new crate.

## Decoders

| Backend | Platforms | Frame output | Build when |
|---|---|---|---|
| libva through [`cros-codecs`](https://docs.rs/crate/cros-codecs/latest) | Linux | `Cpu` first, DMA-BUF later | A Linux driver has no Vulkan Video. |
| FFmpeg (software; VA-API on Linux, D3D11VA on Windows later) | Linux, Windows | `Cpu` first | Version 1, for software decoding, as the owner chose: loaded at run time from an installed FFmpeg, never shipped (T128, T129). Hardware decoding through it later. |
| Media Foundation, with a Direct3D 11 device | Windows | `Cpu` first, the decoder's texture later | Built as `decoder-media-foundation` (#283). |
| MediaCodec, through the NDK | Android | `Cpu` first ([record](decisions/android-version.md#video)) | Built as `decoder-mediacodec` (#267). |
| VideoToolbox | macOS | `Cpu` first, IOSurface later | macOS work starts. `gpu-video` may already cover this. |
| Software H.264 | All | `Cpu` | Version 1, through FFmpeg (row above), as the owner chose. |

## Renderers

| Backend | Platforms | Build when |
|---|---|---|
| `wgpu` on DirectX 12, Metal or OpenGL | All | Vulkan is not available on a device. The same renderer code runs with `Cpu` frames. |
| Software or SDL3 renderer | All | Version 1, as the owner asked: the user can force software rendering. Also the last option when no GPU backend works. |

## macOS

- Apple provides no Vulkan driver. `wgpu` uses Metal on macOS.
- The `gpu-video` documentation states that the crate should work on macOS. This is not tested.
- Three rules keep macOS possible: keep the `VideoDecoder` trait, keep platform-specific code inside backend and packaging crates, and use no Linux-only crate in shared code.

## Android

- The owner asked on 2026-12-20 for an Android version, as an APK that users install by hand and an Android App Bundle for Google Play.
- The research of 2026-12-27 recommends one codebase, starting with a try on a phone ([record](decisions/android-version.md), #220). It requires a controller and has no touch controls, as the owner decided.
- The APK is being built (#267). See [Features](features.md#android-app). Google Play comes after it.
- The macOS rules above also keep Android possible.

## Zero-copy for fallback decoders

A fallback decoder starts with `FrameData::Cpu`. A 1080p NV12 frame is about 3 MB. Add a zero-copy variant per platform only after a measurement shows a useful gain.

## Notes on the fallback crates

- `cros-codecs` is at version 0.0.6. Support for systems other than Linux is a stated non-goal of that crate.
- libva also exists on Windows, as a layer on top of Direct3D 12. It gives no benefit there, so Media Foundation is the Windows fallback, and FFmpeg the one after it.
- FFmpeg uses the LGPL licence. The owner must check the licence terms before distribution.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-27 | Changed | Windows: Media Foundation is the first fallback decoder (#283). |
| 2026-12-27 | Changed | Android: the MediaCodec decoder is built, for the APK (#267). |
| 2026-12-27 | Changed | Android requires a controller, as the owner decided (#220). |
| 2026-12-27 | Changed | Android: what the research recommends, with the MediaCodec output as `Cpu` first (#220). |
| 2026-12-20 | Changed | Two revision rows from 2026-12-11 moved here from the Decoders table, where they had been put by mistake. |
| 2026-12-20 | Added | Android: a MediaCodec decoder row and the plan for its research (#220). |
| 2026-12-11 | Changed | Links to tasks, bugs, specs and summaries point at their GitHub issues and milestones, where they moved. |
| 2026-12-11 | Changed | The software decoder is FFmpeg's, loaded at run time when installed, as the owner chose. |
| 2026-12-11 | Changed | The software H.264 decoder and the software renderer are in version 1, as the owner asked. |
| 2026-12-10 | Created | Planned decoders, renderers and macOS notes from the owner's handover. |
