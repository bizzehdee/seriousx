# T11: Sign-in subcommand

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Features served: [Command-line tool](../docs/features.md#command-line-tool) and [Sign-in and sign-out](../docs/features.md#sign-in-and-sign-out).
- Builds on T7 (configuration), T8 (device code), T9 (Xbox tokens) and T10 (streaming token).

## Scope

In scope:

- The subcommand `seriousx sign-in`, with the option `--config <path>`.
- The dependencies `clap` 4.6.10 (features `std`, `derive`, `help`, `usage`, `error-context`; no default features) and `tokio` 1.54.1 with `rt` and `time` in the `app` crate. The owner approved both. For tests: `wiremock`, `serde_json`, and `tokio` with `macros`.
- A formatter that prints a time as UTC.

Out of scope:

- Storage of the refresh token (T14, T15). The subcommand says that it stored nothing.
- The MSAL token (T16), refresh (T19) and sign-out (T20).
- Log output. The binary installs no log subscriber in this task: `tracing-subscriber` is in the stack document, but this task has no record that the owner approved a version of it.
- Any live sign-in. T12 does that with the owner.

## Behaviour

`seriousx sign-in`:

1. Loads the configuration file: the path of `--config`, or the default path of T7. When the file does not exist, the error names the path and shows the two lines the file must hold, with an empty client ID.
2. Requests a device code and prints the address, the code and the time the code stops working.
3. Polls until the user signs in, then requests the Xbox user token, the XSTS token for the web API, the XSTS token for the streaming service, and the streaming token.
4. Prints the expiry time of the five tokens in UTC, the number of streaming regions and the name of the default region, and one line that says no token was stored.
5. Prints no token, no device code and no user hash, on any path.

Exit status: 0 after a complete sign-in, 1 after a failure, and 2 for a usage error (from `clap`). A failure prints the error and each of its causes on standard error.

`seriousx` without a subcommand prints the help text and exits with 0. The user interface is a later phase.

## Units of work

1. **UTC formatter.** Add `crates/app/src/utc_time.rs` with a function that formats a `SystemTime` as `YYYY-MM-DD HH:MM:SS UTC`, for years 1970 to 9999, and returns a fixed text for a time outside that range. Tests with the six known times of T9, and one time before 1970.

2. **Sign-in sequence.** Add `crates/app/src/sign_in.rs` with the sequence of the "Behaviour" section, steps 2 to 4. It takes the `AuthClient`, the sleep function, the clock and the output as parameters, so that a test needs no wait, no real clock and no terminal. Tests in `crates/app/tests/sign_in.rs`, against a local `wiremock` server with made-up values:
   - A complete sign-in prints the address, the code, the code's expiry and five expiry lines with the expected times, and the output holds none of the made-up tokens, device code or user hash.
   - A declined sign-in returns the "declined" error after the address and code were printed, and prints no expiry line.

3. **Command line.** Add `crates/app/src/cli.rs` with the `clap` definitions and the function that runs a parsed command, and call it from `main.rs`. Tests: `sign-in --config <path>` parses to the path; an unknown subcommand is a usage error; a missing configuration file gives an error text that holds the path and the two lines, and no client ID.

4. **Plan.** Add the subcommand to the command-line section of `docs/features.md`.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` each exit 0 on Windows.
- Every test of units 1 to 3 passes, and the earlier tests still pass.
- `seriousx sign-in --config <a path that does not exist>` exits with 1 and prints the path, observed by running the built binary. It sends no request.
- `seriousx` and `seriousx --help` exit with 0, observed the same way.
