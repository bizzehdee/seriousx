# T27: Subcommand that lists the consoles

## Spec

[spec-TASK-27](../specs/spec-TASK-27.md)

## Work carried out

1. **Stored sign-in.** `use_stored_sign_in` in `crates/app/src/stored_sign_in.rs`, with the errors `Missing` and `Rejected` that name the `sign-in` subcommand.
2. **Listing.** `list_consoles` in `crates/app/src/consoles.rs`.
3. **Command line.** `Command::Consoles` in `crates/app/src/cli.rs`. `start` holds the setup that `sign-in` and `consoles` share: the configuration, the HTTP client, the runtime and the store. `CliError::Output` replaces the use of a sign-in error for a failed write of the help text.
4. **Documents.** [Features](../docs/features.md).

The tests of `app` include the test support of `signalling` by path.

## Deviations from the spec

None.

## Verification

| Command | Windows 11 | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | exit 0 | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 | exit 0 |
| `cargo test --workspace --locked` | exit 0, 148 tests passed | exit 0, 164 tests passed |
| `seriousx consoles --help` | exit 0, with the description and `--config` | not run |
| `seriousx --help` | lists `consoles` | not run |

The 9 new tests: 1 of the command line, 4 in `tests/consoles.rs`, 4 in `tests/stored_sign_in.rs`.

Unverified:

- `seriousx consoles` against the real service. It needs the owner's account, so it was not run. It is part of the acceptance run (T31).
- `run_consoles` itself, which joins the parts, has no test, as `run_sign_in` has none.
