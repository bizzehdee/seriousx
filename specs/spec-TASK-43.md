# T43: Subcommand that writes the H.264 frames to a file

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md), and its done condition: "`ffplay` plays the file and shows the console screen."
- [Protocol](../docs/protocol.md), steps 1 to 9.
- The owner's decision of 2026-12-10 that the command line has subcommands of `seriousx`.

## Scope

In scope, in `crates/app`:

- A `record` subcommand: `seriousx record --output <file> [--console <name or ID>] [--seconds <n>] [--timeout <n>] [--config <path>]`.
- The whole session flow: choose the console, start the session, wait until it is ready, exchange the SDP and the candidates, connect, complete the handshake, and write every video frame to the file in arrival order. The file is then a raw H.264 stream in Annex B form.
- The timers: a keepalive request every 30 seconds and a keyframe request on the control channel every 5 seconds.
- The end: after `--seconds`, or when the connection or the session ends. The session is always stopped.
- A report: the number of frames and bytes, and the average data rate, which is the measurement for assumption A10.
- `docs/features.md`: the subcommand.

Out of scope:

- Stopping on Ctrl+C. It needs the `signal` feature of `tokio`, which may add a package, so it needs the owner's approval first.
- Audio, decoding, a window.

## Design

- **Generic over the transport.** The flow takes any `Transport`, so its tests use a test double with a local HTTP server. The binary passes `WebRtcTransport`.
- **The network is never left waiting.** A keepalive request takes a round trip to the streaming service. While it runs, the loop goes on reading the transport, so that no video packet waits in the socket buffer.
- **The output file must not exist.** The subcommand refuses to overwrite a file.

## Security

- The output of the subcommand holds no token, SDP or candidate.
- The video file holds what the console screen shows. The subcommand says where it wrote it.

## Done when

- Tests pass on Windows and Linux for: the frames in the file, the handshake sent, the keepalive and keyframe timers, the session stopped after success and after a failure, a console that sends no video, and the report.
- The acceptance with a console and `ffplay` is task T46.
