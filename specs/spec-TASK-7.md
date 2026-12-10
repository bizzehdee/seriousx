# T7: Configuration that supplies the client ID

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Features served: [Sign-in and sign-out](../docs/features.md#sign-in-and-sign-out). The task answers risk K1 in [Risks](../docs/risks.md).
- Owner decision of 2026-12-10: the client ID comes from a `seriousx.toml` file in the user's configuration directory, and the repository holds no default value.

## Scope

In scope:

- A validated `ClientId` type in the `auth` crate.
- A loader for `seriousx.toml` in the `app` crate, and the default location of the file.
- The `toml` dependency (1.2.3, MIT OR Apache-2.0, no advisory in OSV on 2026-12-10), and the first dependency between workspace crates: `app` on `auth`.

Out of scope:

- A command-line option that names another file, and the message that tells the user how to create the file. Both belong to T11.
- Any other configuration key.
- A default client ID, and any way to write the file from the client.
- macOS. A Mac follows the Linux rule until macOS work starts.

## Units of work

1. **`ClientId`.** Add `crates/auth/src/client_id.rs` and export `ClientId` and `InvalidClientId` from the crate. `ClientId::new(&str)` accepts 1 to 64 characters, each an ASCII letter, a digit or a hyphen, and rejects every other value. `as_str` returns the value. `Deserialize` applies the same rule. Tests: a GUID-shaped value and a 16-digit hexadecimal value are accepted; an empty value, a value of 65 characters, and values that hold a space, a quote or a non-ASCII letter are rejected; a JSON string deserialises through the same rule.

2. **Configuration directory.** Add `crates/app/src/config_dir.rs` with one function that returns the user's configuration directory from an injected environment lookup. On Windows the directory is `APPDATA`. On every other system it is `XDG_CONFIG_HOME`, or `HOME` joined with `.config` when `XDG_CONFIG_HOME` is unset or relative. A relative value is ignored. Tests, compiled for the matching platform only: the Windows rule; the two Linux rules; a relative value; no value.

3. **Configuration file.** Turn `app` into a library plus the existing binary: add `crates/app/src/lib.rs` and `crates/app/src/config.rs`. The file is `<configuration directory>/seriousx/seriousx.toml`:

   ```toml
   [auth]
   client_id = "<client-id>"
   ```

   `config::default_path()` returns that path. `config::load(path)` reads at most 64 KiB, parses the file with unknown keys rejected, and returns a `Config` that holds the `ClientId`. Failures are values of `ConfigError`: no configuration directory, file not found, read failure, file too large, invalid content. Tests, each on a file in a temporary directory that the test removes: a valid file loads; a missing file gives "not found" with the path; an unknown key, a missing `client_id` and an invalid client ID each give "invalid"; a file of more than 64 KiB gives "too large".

4. **Plan.** Update the client ID row of `docs/data.md` with the file location and the statement that the repository holds no default.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` each exit 0 on Windows.
- Every test of units 1 to 3 that is compiled for Windows passes. The Linux tests of unit 2 are proved by the automated build, not by this task.
- No file that this task adds holds a client ID value.
