# T116: Console choice in the terminal

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Features](../docs/features.md#console-list-and-session-start): "When the account has more than one console, the user chooses one: in the terminal, or in the console picker of the UI."
- The owner's decision of 2026-12-10: the terminal prompt now, and the UI picker in T80.

## Scope

In scope:

- When the account lists more than one console and `--console` is absent, `play`, `record` and `session` print the consoles as a numbered list with their power state and ask for a number. A number outside the list is refused and asked again. The end of the input ends the command with "no console was chosen".
- Only when standard input is a terminal. Otherwise the command ends as today, with the message that names `--console`, so that a script never waits for an answer.
- `play` asks in the terminal from which it was started, while its window is open.

Out of scope:

- The UI picker (T80). Remembering the choice.

## Done when

- Tests: the prompt lists the consoles with their power states and takes a number; it refuses a number outside the list and a word, and asks again; the end of the input gives no choice. Against the mock service, `session` with two consoles and an answer of 2 starts a session on the second; with no answer it ends with "no console was chosen"; with one console or with `--console` it asks nothing.
- The tests of `session` and `record` that need no choice pass unchanged, apart from the new parameter.
- The checks pass on Windows and on Linux.
