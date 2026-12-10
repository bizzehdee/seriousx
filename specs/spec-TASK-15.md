# T15: File store for the refresh token

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- [Data](../docs/data.md): "Fallback: a file that only the user can read."
- Observed on WSL Ubuntu 24.04 on 2026-12-10: with no Secret Service, `KeyringStore::open()` returns `StoreError::Unavailable`.

## Scope

In scope:

- `FileStore` in the `auth` crate, on Unix only. Windows always has Credential Manager, and the file's protection is the Unix permission bits.
- The choice of the store in the `seriousx` binary: the system's credential store, or the file store when the system has none.
- A notice to the user when the file store is in use, because the file is not encrypted.

Out of scope:

- Encryption of the file. A key would have to be stored next to it.
- A fallback on Windows.
- Moving a token from one store to the other.

## Design

**Security decision.** The file holds the refresh token in plain text. Its protection is that only the user can open it. This is weaker than a credential store, so it is used only when the system has none, and the user is told. The plan already names this fallback.

`FileStore`:

- **Location.** The caller passes the directory, and the store names the file `refresh-token` in it. The binary uses the directory `$XDG_DATA_HOME/seriousx`, or `~/.local/share/seriousx` when the variable is unset or relative. The token is data of the application, not configuration.
- **Directory.** `save` creates the directory with mode 0700 when it is missing (the XDG specification asks for 0700). An existing directory must be a real directory, not a symbolic link, with no permission for group or others. Otherwise the store refuses to use it.
- **Write.** `save` writes a temporary file in the same directory, created new with mode 0600, syncs it, and renames it over the token file. A reader sees the old token or the new one, never a part. A temporary file left by a crash is removed first.
- **Read.** `load` refuses a token file that is not a regular file, that group or others can access, or that is longer than 16 KiB. The checks run on the opened file, not on the path. The content must be the token as written: UTF-8 and not empty.
- **Owner.** The store has no call that returns the user ID (`unsafe` is forbidden in the workspace and no dependency is added). A directory with mode 0700 and a file with mode 0600 can be used only by their owner, so success with these modes shows that the user owns them. The store also requires that the file and its directory have the same owner, which covers a privileged user.
- **Errors.** I/O failures give `StoreError::Failed`. A refusal for permissions or file type gives the new `StoreError::Insecure` with a fixed reason. No error holds the content or the path.
- `delete` removes the token file and a left temporary file. A missing file or directory is success.

Choice of the store (binary, Unix):

- `KeyringStore::open()` succeeds: use it. A token file left from an earlier run is deleted, so that no plain-text token stays behind unused.
- It returns `Unavailable`: use the file store.
- Any other error: fail. A credential store that exists and fails is not replaced by a weaker one.
- On Windows the choice is `KeyringStore::open()` alone.

## Units of work

1. **`FileStore`.** `crates/auth/src/file_store.rs`, `#[cfg(unix)]`, and `StoreError::Insecure`. Unit tests in the same file, run on Linux, each in its own directory under the system's temporary directory:
   - Save, load, replace, delete, load again, delete again. The file has mode 0600 and the created directory 0700.
   - `save` creates missing parent directories.
   - No temporary file stays after `save`, and a left temporary file does not stop a `save`.
   - `load` refuses a file with mode 0640, and `load` and `save` refuse a directory with mode 0750; the refused `save` writes nothing.
   - `load` refuses a symbolic link in place of the file, and a symbolic link in place of the directory.
   - `load` refuses a file over the size limit, an empty file and a file that is not UTF-8, and no error text holds the content.
   - `load` and `delete` succeed when the directory does not exist.

2. **Data directory.** `crates/app/src/data_dir.rs`, Unix only: `user_data_dir(get_env)`, with tests for the variable, the relative variable and the home fallback.

3. **Choice.** `crates/app/src/store.rs`: `open_store()` and the notice. Tests of the choice with stand-in results: available, unavailable, another error, unavailable with no data directory. `sign-in` and `sign-out` use `open_store()`; `sign-in` prints the notice.

4. **Documents.** [Data](../docs/data.md), [Authentication](../docs/authentication.md), [Features](../docs/features.md).

## Done when

- The four checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`) each exit 0 on Windows and on Linux (WSL Ubuntu 24.04).
- Every test of units 1 to 3 passes on Linux.
- On WSL, which has no Secret Service, `seriousx sign-out` exits 0.
