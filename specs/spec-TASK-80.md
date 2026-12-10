# T80: Console picker

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): the list of consoles with their power state, and a session start on the selected console. With more than one console the user selects one; with one console it is selected without asking.
- Features served: [User interface](../docs/features.md#user-interface).
- Decision record: [M7 UI structure](../docs/decisions/m7-ui-structure.md): one window, the picker again when a session ends.

## Scope

In scope:

- The console picker's screen: asking the streaming service for the consoles, the list with each console's name and power state as the service reports it, and the reason with "Try again" when the list cannot be had or is empty.
- A session started from the UI, in the same window, with the controller or the keyboard and mouse that the configuration chooses, and the picker again when the session ends with the window open.

Out of scope:

- The stream view's controls and the reason a session ended (T81), the loading screen (T121) and the stages of a session start (T118). Until those exist, the window shows "Starting a session on <name>" until the first picture.
- Waking a console that is off.

## Units of work

1. **Flow.** In `crates/app/src/screens.rs`: the picker's screen with a stage: listing, choosing among entries (name, server ID, power state), starting a session on one, or failed with a reason. Pure functions give the next screen and job: entering the picker lists the consoles; a list of one starts a session on it at once; a list of several is shown to choose from; an empty list or a failed request shows its reason; choosing an entry starts a session on it; "Try again" lists again; the end of a session lists again. Tests: each transition. Done when they pass.
2. **Screen.** Each console is a button with its name, beside its power state; the list can be used with the mouse and with Tab and Enter. The console names are shown on screen only and never logged by this code. Done when the workspace checks pass.
3. **Session in the window.** `show_console` of `play.rs` becomes one async function that both `play` and the UI use, taking the console to start on. In the UI, a session runs on the chosen console by its server ID, in the window, until the session ends or the window closes; a failed session is logged and leads back to the picker. The keyboard and mouse receiver of T108 is kept across sessions. `play` works as before. Done when the workspace checks pass.
4. **Documents and owner check.** `docs/features.md`, with a revision row. The owner, on Linux, signed in: `seriousx` lists the console (with one console, a session starts without asking), shows "Starting a session on <name>", then the console's video with sound, and the controller works; closing the window ends the program; `seriousx play` still works. Done when the owner reports these.

## Done when

- The tests of unit 1 pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check of unit 4 is reported.
- T80 is ticked.
