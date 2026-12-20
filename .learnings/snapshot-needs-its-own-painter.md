# A snapshot is drawn with a painter of its own

Established: 2026-12-20 (#208), adding screenshots.

`Nv12Painter` keeps the picture's size, the viewport and the filter's settings in uniform buffers, which it fills with `queue.write_buffer` while it records a draw (`draw_picture` in `crates/renderer-wgpu/src/nv12_painter.rs`). By the documentation of `Queue::write_buffer`, `wgpu` applies such a write at the start of the next `submit`, not where it was recorded; this was not tried with two draws. So a second draw with the same painter, at another size, in the same submission, would make both draws use the last values written: the window's picture would be drawn at the snapshot's size, or the snapshot at the window's.

The window's painter also has the user's scaling filter, and the sharpened filters run EASU and RCAS even when the picture is drawn at its own size (`enlarges` is true for an equal size), so a snapshot drawn with it would be sharpened.

So `Snapshots` (`crates/renderer-wgpu/src/snapshot.rs`) has its own painter with the bilinear filter, made on the first screenshot, and submits its own encoder. A picture in system memory is uploaded to it a second time; that happens only on a key press. Keep any other drawing at a second size on a painter of its own, or in a submission of its own.
