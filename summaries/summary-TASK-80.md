# T80: Console picker

## Spec

[spec-TASK-80](../specs/spec-TASK-80.md)

## Work carried out

1. **Flow.** `crates/app/src/screens.rs`: `UiScreen::Consoles(PickerStage)` with the stages `Listing`, `Choosing`, `Starting` and `Failed`; `ConsoleEntry` and `entries`; the jobs `ListConsoles` and `StartSession`; the actions `Choose` and `TryAgain`; and the pure transitions `after_list` and `after_session`, with `after_check`, `after_wait` and `after_action` leading to the picker. Five new tests, and the sign-in tests updated for the picker's listing job.
2. **Screen.** `show_picker`: a button for each console with its power state beside it, "Starting a session on <name>" while a session starts or runs, and the reason with "Try again" when the list cannot be had or is empty. The power state is shown as the service gives it.
3. **Session in the window.** `crates/app/src/play.rs`: `stream_console` is the one async function that starts and shows a session; `show_console`, for `play`, and `run_screens`, for the UI, both call it. `run_screens` runs a session itself when the flow asks for one, ends at once when the window closes during it, and otherwise logs how the session ended and lists the consoles again. `crates/app/src/live_session.rs`: `run_live` borrows the gamepad channel's receivers instead of taking them, so the keyboard and mouse receiver stays for the next session. Console names are not logged by this code; the console list is logged as a count only.
4. **Documents.** `docs/features.md`, with a revision row.

## Deviations from the spec

- `show_console` stays, as a thin wrapper for `play` that checks the stored sign-in and prints the frame counts; the spec said it would become the one shared function, and `stream_console` is that function.
- `run_live` still writes "Starting a session on <name>" to standard output, as it did for `play` before T80. So a UI session's output names the console, as `play`'s does; the picker's own code logs no name.
- Not checked by the owner, and unverified: the choice among several consoles (the owner's account has one), the failure reasons with "Try again", the return to the picker after a session that ends with the window open, and keyboard and mouse input in a session started from the UI.
- The owner's check found two faults outside T80's scope, recorded and handled as B7 (fixed) and B8 (left for T120).

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 454 passed, 0 failed, 4 ignored (445 before T80; 5 new for T80 and 4 for B7).
- The owner, on Linux, signed in through the window: `seriousx` listed the one console and started a session on it without asking, and the console's video came up, with the controller working, in a demanding game. Closing the window ended the program with exit code 0, and the session was stopped. `seriousx play` then worked as before.

## Follow-up

- `docs/features.md`, "Backend selection and manual override", still says the live stream is not built; not changed here.
