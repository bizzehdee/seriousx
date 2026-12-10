# T63: Decision record for assumption A7 on the Linux target machine

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- Features served: [Video stream](../docs/features.md#video-stream) and [Latency overlay](../docs/features.md#latency-overlay). The check answers assumption A7 in [Risks](../docs/risks.md) on the Linux target machine.

## Scope

In scope:

- One new recording of the owner's console, made on the Linux machine with `seriousx record`, kept under `target/` and never committed.
- One run of the ignored test `each_frame_of_a_recording_gives_its_picture_at_once` in `crates/decoder-gpu-video/tests/recorded_stream.rs` on the AMD GPU, with `SERIOUSX_H264_SAMPLE` naming that recording.
- The result in the A7 section of `docs/decisions/m4-decode-render-desk-check.md`, next to the Windows measurement, and in the A7 row of `docs/risks.md`.

Out of scope:

- Any change to the decoder or the test.
- The delay per stage in a live session, which is T64.
- Committing the recording, or any value from it that identifies the console.

## Units of work

1. **Measurement and record.** Run `seriousx record --output target/probe/t63.h264 --seconds 30`. Run `cargo test -p seriousx-decoder-gpu-video --test recorded_stream --locked -- --ignored --nocapture` with `SERIOUSX_H264_SAMPLE` set to that file. Add a "Measured on Linux" paragraph to the A7 section of `docs/decisions/m4-decode-render-desk-check.md` that gives the date, the GPU and driver, the test's result and printed figures, and whether the live runs of 2026-12-10 logged the warning "the decoder held a frame". Update the A7 row of `docs/risks.md` and add its revision row. Done when the test has run on the AMD GPU and both documents state the observed result.

## Done when

- The recorded-stream test has run on the AMD GPU of the Linux machine, and its result is recorded.
- `docs/risks.md` states whether A7 holds on a GPU on Linux.
- No recording or console-identifying value is in the repository.
