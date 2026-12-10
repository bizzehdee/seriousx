# T43: Subcommand that writes the H.264 frames to a file

## Spec

[spec-TASK-43](../specs/spec-TASK-43.md)

## Work carried out

1. **Flow.** `run_record` in `crates/app/src/record.rs`: choose the console, start the session, wait until it is ready, exchange the SDP and the candidates, connect, run the handshake, and write each video frame to the file. It works on any `Transport`.
2. **Timers.** A keepalive request every 30 seconds and a keyframe request on the control channel every 5 seconds, the second only after the handshake. While a keepalive request runs, the loop goes on reading the transport.
3. **End.** After `--seconds`, when the connection closes, or when the streaming service says that the session has ended. The session is stopped in every case after its start.
4. **Report.** Frames, bytes, frames after a gap, and the data rate when the video covers a second or more.
5. **Command line.** `seriousx record --output <file> [--console] [--seconds] [--timeout] [--config]` in `crates/app/src/cli.rs`.
6. **Log output.** `crates/app/src/logging.rs` and the `--verbose` option of every subcommand.
7. **Dependencies.** `tracing-subscriber = "=0.3.23"` with default features off and the features `fmt` and `std`, in `crates/app` only, as the owner approved on 2026-12-10. `Cargo.lock` gains three entries, all built: `tracing-subscriber`, `sharded-slab` and `thread_local`. An OSV query for these and for `lazy_static` on 2026-12-10 returned no advisory. `crates/app` now also uses `seriousx-core`, `seriousx-transport` and `tracing`, and the `macros` feature of `tokio`.
8. **Documents.** [Features](../docs/features.md), [Stack](../docs/stack.md), and a learning about the size of a dependency.

## Decisions

- **Only the client's own log messages are written.** The messages of `str0m` and of the HTTP library can hold network addresses and parts of a session description. The secure choice was taken: none of them is written, with or without `--verbose`. The cost is less detail when a connection to the console fails. If T45 needs that detail, a second option for the libraries' messages is the owner's decision.
- **The file is created first and never overwritten.** A path that cannot be written then costs no session. When the run fails before any frame, the empty file is removed.
- **A candidate that the transport refuses is skipped.** The recording fails only when no candidate of the console is usable.

## Deviations from the spec

- The spec lists "the report" without a limit. The data rate is given only when the first and the last frame are a second or more apart. A test showed "130 MB per second over 0.0 seconds" for two frames that arrived together.

## Verification

| Check | Windows | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo build --workspace --all-targets --locked` | pass | pass |
| `cargo test --workspace --locked` | 230 passed, 0 failed | 246 passed, 0 failed |

Sixteen tests are new: nine of the recording with a local HTTP server and a scripted transport, two of the report, two of the log filter, three of the command line.

Run by hand on Windows: `seriousx record --help`, and `seriousx record --output` with a file that exists, which printed the error and left the file as it was. That run reaches no network and no credential store.

Unverified:

- `seriousx record` against a console. The agent did not run it. This is T45 and T46.
- The removal of an empty file after a failed run, and the line that names the file. They are in `cli.rs`, which the tests reach only up to the parsing of the arguments.
- The wait for the SDP answer and for the candidates uses the real clock and was tested only with an answer that is there at once.

## Follow-up

- Stop the session on Ctrl+C. It needs the `signal` feature of `tokio`, and so the owner's approval if it adds a package.
- Answer the console's disconnect request (see T40).
