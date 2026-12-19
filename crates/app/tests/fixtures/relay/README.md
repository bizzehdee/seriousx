# Relay and replay fixture

`testsrc-64x64.h264` is ten 64×64 frames of FFmpeg's test picture, in Annex B form, with an access unit delimiter before each frame. It's used by the ignored `ffprobe` tests in `crates/app/src/transport_stream/muxer.rs` and `crates/app/src/relay.rs` (#206), and `crates/app/src/replay.rs` (#207). Made with FFmpeg 8.0.1 and `libx264`:

```sh
ffmpeg -f lavfi -i testsrc=size=64x64:rate=60 -frames:v 10 -c:v libx264 \
  -preset ultrafast -tune zerolatency -g 10 -x264-params aud=1 \
  -bsf:v h264_mp4toannexb -f h264 testsrc-64x64.h264
```
