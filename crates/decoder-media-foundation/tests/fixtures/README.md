# Decoder fixture

`testsrc-320x180.h264` is ten frames of FFmpeg's test picture with one slice each, in Annex B form and 4:2:0, as a console sends its own. Its 180 rows are coded as 192, so the decoder has to say which part is shown. Made with FFmpeg 8.0.1 and `libx264`:

```sh
ffmpeg -f lavfi -i testsrc=size=320x180:rate=60 -frames:v 10 \
  -pix_fmt yuv420p -c:v libx264 -profile:v high -preset ultrafast \
  -tune zerolatency -g 10 -x264-params aud=1:sliced-threads=0:slices=1 \
  -bsf:v h264_mp4toannexb -f h264 testsrc-320x180.h264
```
