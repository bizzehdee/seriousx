# T141: Bitrate and resolution in the latency overlay

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). The owner asked on 2026-12-11: "in the f3 panel, can we also show bitrate and resolution".
- Feature: [Latency overlay](../docs/features.md#latency-overlay).

## Behaviour

- Two lines join the overlay, after the frames per second and before the audio line, with the owner's words as their names:
  - `bitrate   12.3 Mbit/s`: the encoded video that arrived over the overlay's last period, every frame counted, whether it was shown or not. Audio is not counted: it is a small part of the stream, and the line names the video's rate as a player would.
  - `resolution 1920×1080`: the size of the last picture shown.
- Both change with the other lines, once a second, and hide with them.

## Units of work

1. `crates/pipeline/src/data_rate.rs`: `DataRate`, which counts bytes from the first frame of a period and gives bits per second when the period is taken; the two lines' text. Tests: the rate over a period, a fresh start after each take, nothing before any byte, the lines' text.
2. `crates/app/src/play.rs`: counts each encoded frame given to the decoder, and adds both lines when the delay meter gives a summary.
3. `docs/features.md` (Latency overlay), revision rows.

## Done when

- The tests and the Windows and WSL checks pass.
- The owner sees both lines in a live session.
