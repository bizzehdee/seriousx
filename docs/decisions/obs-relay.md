# Relaying the stream to OBS Studio

Researched on 2026-12-19 by the code agent, for [#206](https://github.com/bizzehdee/seriousx/issues/206). The sources and the details for the build are in the [extract](../../research/extracts/obs-relay.md). No run with OBS itself: everything below about OBS comes from its source code, not from OBS running. What was run is FFmpeg 8.0.1 on the Linux development machine. OBS reads network inputs through FFmpeg.

## The question

How can the client give OBS the console's video and sound, as they arrive and without re-encoding, with the least effect on the player's delay?

## What holds whatever is chosen

- **The tap.** `Screen::take` and `Screen::take_audio` get every frame and sound packet as `Arc<[u8]>` before decoding. The relay clones the `Arc` and sends it over a bounded channel to a thread of its own, which does all the muxing and sending. When that channel is full, the relay drops the item and the player carries on. The per-frame cost on the stream's path is an `Arc` clone and a channel send.
- **The container: MPEG-TS.** FFmpeg reads it from a socket, and so OBS does too. It carries H.264 (stream type `0x1b`) and Opus (stream type `0x06`, with the `Opus` registration descriptor). Checked: FFmpeg 8.0.1 found both streams in a live MPEG-TS sent over loopback UDP. Other containers that FFmpeg streams, such as FLV and Matroska, were not checked.
- **One clock.** Each stream's first RTP time is tied to its arrival time on one shared epoch, so the video and the sound start in step.
- **SPS and PPS before every keyframe**, as `Recorder` already does. A reader that joins needs both, and FFmpeg found the streams only at the first keyframe after it joined (checked).
- **Off by default.** It listens or sends only on the loopback address, never on another interface. Nothing about the stream goes into the log.

## Making the MPEG-TS

| | Own muxer in Rust | A crate | libavformat of an installed FFmpeg |
|---|---|---|---|
| What it is | PAT, PMT with the Opus descriptors, PES, PCR, CRC-32, Opus control header, access unit delimiter | One of `mpeg-ts`, `libmpegts`, `xmpegts`, `tst-core` | Loaded at run time, like the decoder `ffmpeg` |
| Size | Estimated at 400 to 600 lines with tests (unverified until written) | Smaller in our code | Smaller in our code, plus loading code |
| Dependency | None | One crate and what it brings. All four are young or change often: `mpeg-ts` made 20 releases since June 2026, the newest today. Whether each writes Opus is unchecked. | None to build; FFmpeg must be installed |
| Works without FFmpeg | Yes | Yes | No |
| Risk | Our own code: proved by tests that `ffprobe` reads its output | Churn and supply chain | `AVFormatContext` and `AVCodecParameters` fields differ across FFmpeg 4.4 to 9.1, as `AVFrame`'s do ([learning](../../.learnings/ffmpeg-frame-head-is-stable.md)). Its muxer batches audio unless `pes_payload_size` is 0. |

Recommended: **our own muxer**. The format is small and fixed, and it adds no dependency. It can't break on an FFmpeg version, and every byte of it can be tested.

## The transport

| | A. UDP to `127.0.0.1:<port>` | B. TCP, the client listening on `127.0.0.1:<port>` | C. Unix socket in the user's runtime folder |
|---|---|---|---|
| OBS input | `udp://127.0.0.1:<port>` | `tcp://127.0.0.1:<port>` | `unix://<path>` |
| Systems | Both | Both | Linux only. FFmpeg builds `unix://` only where `sys/un.h` exists; the Windows builds of OBS are unchecked. |
| Passive | Yes: the client sends whether or not anyone reads | Yes: the client accepts one reader at a time and sends nothing without one | As B |
| Who can read it | Any program on the computer that binds the port first, under any account | Any program on the computer that connects first, under any account | Only the user: the folder is the user's alone |
| First picture after OBS joins | At the next keyframe, up to 5 s, because the client cannot tell when OBS joins | At once: on a connection, the client asks the console for a keyframe | As B |
| A reader that falls behind | The system drops datagrams; the next keyframe repairs the picture | The client sees its send buffer full and drops whole frames until the next keyframe, so the player never waits | As B |
| Code | Least | A listener and one connection | As B; the socket file is removed at the end |
| Unchecked | OBS's own delay on it | OBS's own delay on it | Whether the OBS Flatpak can reach the runtime folder |

Security and privacy: the relay's content is what the console's screen shows, which the docs already tell users to treat as private (`seriousx record`). Only C keeps it from the computer's other accounts. A and B expose it to every account on the computer while the relay runs, and to nothing beyond the computer. That is a real tradeoff: C is the safer side, but it works only on Linux and is unchecked with OBS's packaging.

Recommended: **B on both systems**, with the exposure stated in the setting's text and in the docs, and **C in its place on Linux if the owner wants the safer side** there. B gives the picture as soon as OBS connects and handles a slow reader explicitly, at the cost of a listener.

## What OBS adds, and how it is measured

Unchecked until a run with OBS. From OBS's code, setting "Network Buffering" to 0 sets `AVFMT_FLAG_NOBUFFER`, and "FFmpeg Options" can pass demuxer options such as `probesize` and `analyzeduration`. OBS times frames from their PTS against its own clock. The build's check is in two parts:

- `seriousx play --measure` with the relay off, then on with OBS reading, compared stage by stage. This tests the claim that the player's delay doesn't change.
- The owner's look in OBS on Linux and on Windows: the picture, the sound in step with it, and the time to the first picture.

## Options for the owner

1. **Muxer:** our own (recommended), a crate, or FFmpeg's libavformat.
2. **Transport:** B, TCP on loopback, on both systems (recommended); C, a Unix socket, on Linux with B on Windows; or A, UDP.
3. **Settings:** a `[relay]` table in `seriousx.toml` with `enabled` (false by default) and `port`, or `path` for C. An entry in the settings window that shows the address to paste into OBS. `play --relay <port>` for one run. The number of the default port is a further choice.
4. **Crate:** the relay in a new backend crate, `crates/relay` (an architectural change, needing approval), or as a module of `crates/app`, like `recording.rs`.

## Result

The owner chose on 2026-12-19:

- **Muxer:** our own, in Rust.
- **Transport:** A, UDP to `127.0.0.1:<port>`, on both systems. The owner chose it knowing the exposure set out above: while the relay runs, any program on the computer that binds the port first can read the stream, and OBS shows a picture only from the next keyframe, up to 5 s after it starts reading. The setting's text and the docs say so.
- **Placement:** a module of `crates/app`, beside `recording.rs`. It needs no `unsafe` and no system call beyond the standard library's `UdpSocket`, so the architecture does not change.
- **Settings:** a `[relay]` table in `seriousx.toml` (`enabled`, `port`), an entry in the settings window that shows the address for OBS, and `play --relay <port>`.

Chosen by the code agent, which the owner can change: the default port, 23550. It is below the systems' ephemeral port ranges (Linux 32768 to 60999 on the development machine; Windows from 49152), absent from `/etc/services` on the development machine, and not bound there. Whether IANA has assigned it is unchecked.

The build is specified in [#206](https://github.com/bizzehdee/seriousx/issues/206) as step 2.
