# T28: Subcommand that starts a session

## Spec

[spec-TASK-28](../specs/spec-TASK-28.md)

## Work carried out

1. **Stop request.** `SignallingClient::stop_session` in `crates/signalling/src/stop.rs`, with `Http::delete` in `auth`.
2. **Session.** `run_session` in `crates/app/src/session.rs`: the console choice, the start, the wait, the report and the stop.
3. **Command line.** `Command::Session` with `--console`, `--timeout` and `--config`. `start_signed_in` holds what `consoles` and `session` share.
4. **Documents.** [Features](../docs/features.md), [Protocol](../docs/protocol.md), `NOTICE` entry 12.

## Decisions the owner can reverse

- **The subcommand stops the session**, on success and on failure. The task text names the start and the report only. See the spec.
- **The time limit is 1 to 3600 seconds.** The owner set the default of 60; the limits are the agent's.
- **A console is chosen by server ID first, then by exact name.** Names are compared exactly, with their case.

## Deviations from the spec

None.

## Verification

| Command | Windows 11 | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | exit 0 | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 | exit 0 |
| `cargo test --workspace --locked` | exit 0, 167 tests passed | exit 0, 183 tests passed |
| `seriousx session --help` | exit 0, with the three options and the default of 60 | not run |
| `seriousx session --timeout 0` | exit 2, "0 is not in 1..=3600" | not run |

The first run of `cargo test` on Windows failed in one new test, whose expectation was wrong: `clap` reads `--timeout -1` as an unknown option, not as a value outside the limits. The test now expects a usage error of either kind. The run in the table is the second one.

The 19 new tests: 3 in `crates/signalling/tests/session_stop.rs`, 3 of the command line, 13 in `crates/app/tests/session.rs`.

Unverified:

- `seriousx session` against the real service and console. It needs the owner's account and console, so it was not run. It is the acceptance run (T31), and it answers assumption A9 (T30).
- The stop request against the real service, and the status it answers with.
- `run_session` in `cli.rs`, which joins the parts, has no test.
- A stop of the subcommand with Ctrl+C during the wait does not stop the session.

## Follow-up

- Stop the session when the user interrupts the subcommand.
