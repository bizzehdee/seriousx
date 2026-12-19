# A reader that joins an MPEG-TS stream waits for a keyframe; FFmpeg's muxer batches audio

Established: 2026-12-19 (#206), with FFmpeg 8.0.1 on the Linux development machine.

- **Joining mid-stream.** A reader that starts on a live MPEG-TS stream finds no stream until a keyframe arrives with its SPS and PPS. `ffprobe` joined a UDP stream 1.3 s in, with a keyframe every 5 s, and took 4.8 s to report the streams, logging "non-existing PPS 0 referenced" until then. OBS's Media Source opens inputs the same way (`avformat_find_stream_info`). So the relay to OBS puts the last SPS and PPS before every keyframe, and its video starts only at a keyframe. Over UDP it cannot tell when a reader joins, so it cannot ask for a keyframe then: OBS waits for the client's periodic request, every 5 s.
- **Audio batching.** FFmpeg's `mpegts` muxer puts audio packets together into one PES of at least `pes_payload_size` bytes (2930 by default), or up to 120 ms of Opus (`libavformat/mpegtsenc.c`, n9.1). That delays the sound by up to the batch's length. `-pes_payload_size 0` writes one PES per packet. The client's own muxer (`crates/app/src/transport_stream/muxer.rs`, which the instant replay also uses since #207) always writes one per packet.

Details and sources: [the extract](../research/extracts/obs-relay.md).
