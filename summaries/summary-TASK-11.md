# T11: Sign-in subcommand

## Spec

[spec-TASK-11](../specs/spec-TASK-11.md)

## Work carried out

1. **UTC formatter.** `crates/app/src/utc_time.rs`. Two tests.
2. **Sign-in sequence.** `crates/app/src/sign_in.rs`: `sign_in` and `SignInError`. Two tests in `crates/app/tests/sign_in.rs`; the first compares the whole output with the expected text.
3. **Command line.** `crates/app/src/cli.rs`: `Cli`, `Command`, `CliError`, `run`. `main.rs` parses the arguments and calls `run`. Five tests. `Cargo.toml` pins `clap` 4.6.10; OSV listed no advisory for it on 2026-12-10. `Cargo.lock` now lists 207 packages.
4. **Plan.** `docs/features.md` names the subcommand.

Also added: two entries in `.learnings/` (the `reqwest` features, and CRLF working files).

## Deviations from the spec

- Unit 3 has two tests the spec did not list: no subcommand parses to "no command", and an error is written with its causes.
- Unit 1 tests a time after the year 9999 as well as a time before 1970.

## Verification

Run on Windows with cargo 1.100.1:

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 |
| `cargo test --workspace --locked` | exit 0, 49 tests passed (17 in `seriousx-app`, 32 in `seriousx-auth`) |
| `seriousx` | exit 0, prints the help text |
| `seriousx --help` | exit 0 |
| `seriousx sign-in --config ./no-such-file.toml` | exit 1, prints the path and the two lines of the file |
| `seriousx nope` | exit 2, usage error |

Unverified:

- A sign-in against Microsoft and Xbox. The subcommand has sent no request to a real service. Task T12 does that with the owner.
- The subcommand with a configuration file that exists: that path sends a request to Microsoft, so it was not run. The tests cover the loader (T7) and the sequence (this task) separately.

## Follow-up

- The binary installs no log subscriber, so the log events of the `auth` crate go nowhere. `tracing-subscriber` needs a version check and the owner's approval before it is added.
