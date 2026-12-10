# T104: Built-in default client ID

## Spec

[spec-TASK-104](../specs/spec-TASK-104.md)

## Work carried out

1. **Default.** `DEFAULT_CLIENT_ID` in `crates/app/src/config.rs`, copied by a script from line 31 of the archived `msal.ts`. `Config` and `AuthSection` have defaults, and `load_default()` returns them when no file exists at the default location. `CliError::MissingConfig` is removed. Four new tests in `config.rs`; the test of a missing named file in `cli.rs` is changed.
2. **Documents.** [Data](../docs/data.md), risk K1 in [Risks](../docs/risks.md), [Features](../docs/features.md), and `NOTICE` entry 6.

## Deviations from the spec

None.

## Verification

The four checks, with cargo 1.100.1:

| System | Observed result |
|---|---|
| Windows 11 | Each check exit 0. 94 tests passed. |
| Linux (WSL Ubuntu 24.04) | Each check exit 0. 110 tests passed. |
| Windows, `seriousx sign-in --config ./no-such-file.toml` | exit 1, "the configuration file ./no-such-file.toml does not exist" |

Unverified:

- A real sign-in with no configuration file. It contacts Microsoft with the owner's account, so it is the owner's to run. The owner's `seriousx.toml` holds the same value as the default.

## Follow-up

None.
