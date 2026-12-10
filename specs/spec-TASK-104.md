# T104: Built-in default client ID

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- The owner's instruction of 2026-12-10: "default the clientid in toml to the built in clientid". It replaces the owner's earlier decision, recorded in [T7](spec-TASK-7.md), that the repository holds no default.
- The value: `_clientId` in the archived `research/sources/xal-node-c59ae43b/src/msal.ts`, line 31. It is the client ID the owner's sign-ins used.
- Risk K1 in [Risks](../docs/risks.md).

## Scope

In scope:

- A default client ID in the configuration module of the `seriousx` binary.
- `client_id` in `seriousx.toml` replaces the default. The `[auth]` table, the key and the file itself become optional.
- The documents that say the repository holds no default.

Out of scope:

- The owner's own `seriousx.toml`. It holds the same value and keeps working.
- A self-registered client ID (T103).

## Design

- **One place.** The value is one constant in `crates/app/src/config.rs`. No other code holds it, and the `auth` crate still receives the client ID as a parameter. This keeps the mitigation of K1: when Microsoft blocks the value, a user replaces it in the configuration file without a new build.
- **Not a secret.** A client ID of a public client identifies an application. It is in the public source of the reference project, and in the archive of it in this repository.
- **The default location is optional.** When no file exists at the default location, or no configuration directory is known, the client uses the defaults.
- **A named file must exist.** `--config <path>` with a missing file stays an error: the user asked for that file.
- **An invalid file stays an error.** The client does not fall back to the default when the file cannot be read or holds an unknown key or an invalid value.
- **Provenance.** A test compares the constant with the archived reference source, so the value is not taken from memory and a later edit of it is seen.

## Units of work

1. **Default.** `Config` and `AuthSection` get defaults; `load_default()` loads the file at the default location or returns the defaults. `CliError::MissingConfig`, which explained how to create the file, goes: a missing named file is reported by `ConfigError::NotFound`. Tests in `crates/app/src/config.rs`:
   - An empty file and a file with an empty `[auth]` table give the default client ID.
   - A file with `client_id` gives that value (the existing test).
   - A missing file at the given default location gives the defaults.
   - An unknown key and an invalid value are still rejected.
   - The default is a valid client ID and is the value of the archived reference source.

   Test in `crates/app/src/cli.rs`: `sign-in --config` with a missing file is an error that names the path.

2. **Documents.** [Data](../docs/data.md), risk K1 in [Risks](../docs/risks.md), [Features](../docs/features.md), and a `NOTICE` entry for the value.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` each exit 0 on Windows and on Linux (WSL Ubuntu 24.04).
- Every test of unit 1 passes.
- `seriousx sign-in --config ./no-such-file.toml` exits 1 and names the path.
