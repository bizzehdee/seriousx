# T116 summary: console choice in the terminal

Spec: [spec-TASK-116](../specs/spec-TASK-116.md). Finished on 2026-12-10. Commit `3e58841`.

## What was done

- `console_prompt` (`crates/app/src/console_prompt.rs`): `ask_in_terminal` lists the consoles as "1. Name (power state)" and reads numbers until one names a console or the input ends. It asks only when standard input is a terminal.
- `session`: `AskConsole`, `SessionError::NoChoice` ("no console was chosen") and `choose_or_ask`, which asks only where `choose` would end with "the account has N consoles".
- `run_session`, `LiveOptions` and `RecordOptions` take the asking function; `session`, `record` and `play` pass the terminal prompt.
- [Features](../docs/features.md): the prompt in the command-line tool.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 328 | 0 |
| Linux (WSL) | 345 | 0 |

Six tests are new: three of the prompt, three of `session` against the mock service (an answer starts a session on the chosen console; no answer starts none; one console or a named one asks nothing). The existing tests of `session` call the same helper as before; those of `record` gained `ask_console: None` in their options.

## Deviations from the spec

None.

## Not verified

- The prompt in a real terminal with an account of several consoles: the owner's account has one.
- `play` asks in the terminal while its window is open and black. Whether that is clear enough is the owner's call; T80 brings the choice into the UI.
