# Relaying the stream to OBS Studio

For #206, retrieved 2026-12-19. The FFmpeg documentation excerpts, the crates.io data and the OSV result are archived in `research/sources/obs-relay-2026-12-19/`. Code is cited, not kept:

- OBS Studio, tag 33.0.3 (commit `d4ec27c7db571599ba8057c918a327d4350b4da4`): `plugins/obs-ffmpeg/obs-ffmpeg-source.c` and `shared/media-playback/media-playback/media.c`.
- FFmpeg, tag n9.1 (commit `9d106a4c5a139fac2a62c349817017191217a9d8`): `libavformat/mpegtsenc.c`, `libavformat/mpegts.c` and `configure`.

The options and the recommendation are in the [decision record](../../docs/decisions/obs-relay.md).

## How OBS's Media Source reads a network input

From `obs-ffmpeg-source.c` and `media.c`:

- With "Local File" unticked, the source takes an "Input" (a URL), an "Input Format" (an FFmpeg demuxer name, optional), "Network Buffering" (0 to 16 MB, 2 by default), "FFmpeg Options" (text), "Use hardware decoding when available", and "Reconnect Delay" (1 to 60 s, 10 by default).
- `init_avformat` calls `avformat_open_input(path, format, opts)` and then `avformat_find_stream_info`. The options dictionary holds:
  - `buffer_size` = the buffering in bytes (not for `rist`);
  - every `key=value` pair of "FFmpeg Options", split on spaces;
  - `stimeout` = 30 s for a network input.
- Network Buffering 0 sets `AVFMT_FLAG_NOBUFFER` on the format context.
- Frames are timed against the system clock from their PTS (`play_sys_ts`, `start_ts`, `next_pts_ns`). So the relay's timestamps must rise steadily and share one clock for video and sound.
- A network input that ends is opened again after the reconnect delay.

So OBS reads whatever its FFmpeg can open from a URL.

## FFmpeg's protocols (n9.1 documentation)

- `udp://host:port`: reading binds the port. The receive buffer is 384 KB by default, and a receive thread with a FIFO of 7×4096 TS packets runs when threads are enabled (`fifo_size`, `overrun_nonfatal`).
- `tcp://host:port`: the reader connects. `?listen=1` would make FFmpeg the server, which is not wanted here, because OBS reads. Also has `tcp_nodelay`, `recv_buffer_size` and `timeout`.
- `unix://path`: a Unix socket, `type=stream|datagram|seqpacket`, `listen`. `configure` builds it only where `sys/un.h` exists (`unix_protocol_deps="sys_un_h"`).
- The FFmpeg 8.0.1 of the Linux development machine (Ubuntu) lists `tcp`, `udp` and `unix` among its protocols.

## MPEG-TS as FFmpeg writes it

From `mpegtsenc.c`:

- **Opus**: stream type `0x06` (private data). The PMT entry has a registration descriptor `Opus` (tag 5, length 4) and a DVB extension descriptor (tag `0x7f`, length 2) with `0x80` (the provisional Opus tag) and the channel configuration byte. For stereo with mapping family 0, that byte is the number of channels, 2.
- **Each Opus packet** in the PES payload is preceded by a control header:
  - `0x7f 0xe0` (the 11-bit prefix `0x3ff`, plus flags `0x10` for a start trim and `0x08` for an end trim);
  - then the packet size as a run of `0xff` bytes followed by the remainder (`size / 255` bytes of 255, then `size % 255`);
  - then the packet.
- **Audio batching**: FFmpeg's muxer queues audio packets into one PES of at least `pes_payload_size` bytes (2930 by default), or up to 120 ms of Opus. With the default, that delays the sound. `pes_payload_size 0` gives one PES per packet.
- **H.264**: stream type `0x1b`. FFmpeg puts an access unit delimiter before each frame that lacks one (`h26x_prefix_aud`) and writes one PES per frame.
- **PCR**: `pcr_period` defaults to the highest multiple of the frame time under 100 ms for VBR streams.

From `mpegts.c`: the demuxer recognises the `Opus` registration and the `0x80` extension descriptor, and builds the decoder's extradata from the channel configuration byte.

## Checked on the development machine (2026-12-19, FFmpeg 8.0.1)

- `ffmpeg` sent a live 1280×720, 60 fps H.264 test picture (`libx264`, `zerolatency`) and stereo 48 kHz Opus as MPEG-TS, with `pes_payload_size 0`, to `udp://127.0.0.1:<port>?pkt_size=1316` at real-time speed. `ffprobe -fflags nobuffer` on the same port found both streams: `h264` 1280×720 and `opus` 48000 Hz, 2 channels.
- With a keyframe every 300 frames (5 s), a reader that joined 1.3 s in took 4.8 s to find the streams. The H.264 decoder logged "non-existing PPS 0 referenced" until the next keyframe. So a reader that joins shows nothing until a keyframe with its SPS and PPS arrives.

## What the client already has

- `EncodedVideoFrame` and `EncodedAudioPacket` (`crates/core`) carry `data: Arc<[u8]>`, a `u64` RTP timestamp (video at 90 kHz, sound at 48 kHz), `received_at` and `contiguous`. The video is in Annex B form.
- Both reach `Screen::take` and `Screen::take_audio` (`crates/app/src/play.rs`). `take` already gives the recorder each frame before decoding, and returns `Wants::Keyframe` when the recorder waits for one, which makes `live_session` ask the console for a keyframe.
- `Recorder` keeps the stream's last SPS and PPS (`ParameterSets`, `crates/app/src/recording.rs`) and puts them before a keyframe that lacks them.
- The sound is `opus/48000/2` ([audio desk check](../../docs/decisions/m5-audio-desk-check.md)), decoded as `CHANNELS = 2` (`crates/audio/src/decoder.rs`).
- The video and sound RTP clocks start at unrelated values. To put them on one MPEG-TS clock (90 kHz), each stream's first timestamp has to be tied to its arrival time on one shared `Instant` epoch, and later timestamps follow by their RTP difference (sound × 90 / 48 = × 15 / 8).

## Crates that might write MPEG-TS (crates.io, 2026-12-19)

| Crate | First release | Releases | Latest | Licence |
|---|---|---|---|---|
| `mpeg-ts` | 2026-06-28 | 20 | 0.12.2, 2026-12-19 | MIT OR Apache-2.0 |
| `libmpegts` | 2026-02-11 | 29 | 0.8.2, 2026-11-09 | MIT |
| `xmpegts` | 2021-08-17 | 16 | 0.3.2, 2026-12-15 | MIT |
| `tst-core` | 2026-08-01 | 8 | 0.10.0, 2026-11-12 | MIT OR Apache-2.0 |
| `mpegts` | 2017-06-27 | 3 | 0.1.2, 2018-10-27 | MIT |

OSV lists no advisory for any of them at those versions. Not checked: whether each one writes Opus with the descriptors above, and whether each writes one PES per audio packet.
