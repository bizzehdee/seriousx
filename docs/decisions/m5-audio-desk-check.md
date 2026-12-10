# Audio desk check: an Opus decoder and `cpal`

Checked on 2026-12-10 by reading the releases' source in the `cargo` registry cache and by resolving them in a copy of the workspace outside the repository. Nothing was built, and no sound was played.

## What the console sends

From the recorded SDP answer (`crates/signalling/tests/fixtures/sdp-answer.json`): one audio section, `opus/48000/2`, with `minptime=10;useinbandfec=1`. So the decoder must take 48 kHz stereo Opus, and should use the in-band forward error correction (FEC) that the console sends.

The transport offers Opus in both directions and today drops every audio packet: it gives only video frames to its caller (`crates/transport/src/webrtc.rs`, `video_frame`).

## The decoders

| | `opus` 0.4.0 | `opus-pure` 0.2.6 |
|---|---|---|
| What it is | Bindings to libopus, the reference C library | Opus written in Rust, "byte-exact with libopus 1.6.1 everywhere the format allows it" (its README) |
| Newest release | 2026-08-23 | 2026-11-30; first release 2026-08-27 |
| Licence | MIT or Apache-2.0; libopus through `opusic-sys` 0.7.9, BSD-3-Clause | BSD-3-Clause |
| Repository | `SpaceManiac/opus-rs`: 9 contributors, last push 2026-08-23 | `stephenberry/opus-pure`: 4 contributors, last push 2026-11-30 |
| Downloads | 5.1 million | 0.76 million |
| Native build | `opusic-sys` builds its bundled libopus with CMake by default; on Linux it can use the system's through `pkg-config` | None: no `build.rs`, no dependency |
| Loss concealment and FEC | libopus's, through the bindings | `decode` with an empty packet conceals a loss; `decode_fec` on the next packet recovers it (`src/decoder.rs`) |
| Unsafe code | In libopus (C) and the bindings | 164 occurrences of `unsafe` in its source, not reviewed |
| Its own checks | libopus's | 334 tests, decoder conformance tests, a fuzz corpus (its README and `tests/`) |

Other pure-Rust decoders were seen and not taken further: `opus-rs` 0.1.42 (2026-02, 40 releases), `opus1` 0.3.0 (2026-10, 11 thousand downloads), `symphonia-opus` 0.1.3 (2026-11, 27 thousand downloads).

## Audio output: `cpal` 0.18.2

- Newest release 2026-08-16, Apache-2.0, `RustAudio/cpal` with 100 or more contributors, last push 2026-12-10, 33 million downloads.
- No default features. Windows uses WASAPI through the `windows` crate, already in the tree. Linux uses ALSA through `alsa` 0.11.0 and `alsa-sys` 0.4.0, which is not optional there.
- `alsa-sys` needs `pkg-config` and the ALSA development files at build time (`build.rs`: `pkg_config::Config::new().probe("alsa")`). On Ubuntu they are the packages `pkg-config` and `libasound2-dev`. A desktop with PulseAudio or PipeWire takes ALSA through their ALSA plugins.

## Size of the tree

Measured with `cargo generate-lockfile` and `cargo tree -p seriousx-audio` in a copy of the workspace at commit `80cc765`. "Built" counts the added packages that `cargo tree` lists for the target.

| Set | Lock entries added | Built on Windows | Built on Linux |
|---|---|---|---|
| `cpal` alone | 10 | 2 | 4 |
| `opus-pure` and `cpal` | 11 | 3 | 5 |
| `opus` and `cpal` | 12 | 4 | 6 |

The other added entries are for Apple and Android targets.

## Advisories

The [OSV query](../../research/sources/osv-m5-audio-tree-2026-12-10.json) of every added package, 13 in all: no result.

## The development machines

| Tool | Windows | WSL (Ubuntu 24.04) |
|---|---|---|
| CMake, for bundled libopus | Absent | 3.28.3 |
| `pkg-config`, for `cpal` on Linux | Not needed | Absent |
| `libasound2-dev`, for `cpal` on Linux | Not needed | Absent; the run-time library `libasound.so.2` is present |

So `cpal` cannot be built in WSL until the owner installs `pkg-config` and `libasound2-dev`, and `opus` cannot be built on Windows until CMake is installed. The CI runners are T66.

## Not verified

- `opus-pure`'s claims of conformance, beyond reading its README and the names of its tests.
- Either decoder on the console's audio.

## Decision

The owner decided on 2026-12-10:

- **Decoder: `opus-pure` 0.2.6**, `opus-pure = "=0.2.6"`. No C and no build tool is needed on any machine. It replaces `opus`, which the stack named.
- **Output: `cpal` 0.18.2**, `cpal = "=0.18.2"`, with no features.
- **The Linux packages:** the owner installs `pkg-config` and `libasound2-dev` in WSL and on the Linux target machine. The agent uses no `sudo`. The CI runners install them in T66.

Each line enters the workspace with the task that first uses it. `opus-pure` is under BSD-3-Clause, whose notice a package must carry; the packages are phase 9.
