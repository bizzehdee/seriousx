# T79: Sign-in screen

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md).
- Features served: [User interface](../docs/features.md#user-interface), [Sign-in and sign-out](../docs/features.md#sign-in-and-sign-out).
- Decision record: [M7 UI structure](../docs/decisions/m7-ui-structure.md).
- Owner's decisions of 2026-12-10: the screen requests a code as soon as it shows; it gives the minutes the code still works.

## Scope

In scope:

- The sign-in screen of the UI: the web address and the code of `AuthState::AwaitingUser`, the minutes left, and the reason when the sign-in fails or the code expires, with a way to get a new code.
- The console picker's screen after a sign-in.

Out of scope:

- Opening the browser from the window: `egui-winit`'s `links` feature is off, and a crate for it would need the owner's approval.
- Copying the code: the clipboard is off, as the owner decided.
- The console picker's content (T80).

## Units of work

1. **Flow.** In `crates/app/src/screens.rs`: the sign-in screen holds a note (why a stored sign-in could not be used, from T78) and a stage: asking for a code, waiting for the user, or failed with a reason. Pure functions give the next screen and the next job after each step: the check of the stored sign-in (a sign-in screen asks for a code at once); the code request (waiting, then wait for the user; or failed); the wait (the console picker; or failed). The reason for a failure: the code expired; the sign-in was declined; Microsoft could not be reached; or the sign-in failed. The "Get a new code" action of a failed screen asks for a code again. Tests: each transition and each reason. Done when they pass.
2. **Screen.** The screen shows the address and the code from `TokenManager::state()` while it is `AwaitingUser`, large enough to read from across a room, with "The code works for N more minutes" ("1 more minute", "less than a minute"), and draws itself again every 10 seconds while it waits. The address and the code are shown on screen only, and never logged. Tests: the minutes-left text at its edges. Done when they pass.
3. **Loop.** `run_screens` in `play.rs` runs one job at a time (the check, the code request, the wait) beside the window's input, and starts the next job that unit 1 gives. A press of "Get a new code" starts a request. Done when the workspace checks pass.
4. **Documents and owner check.** `docs/features.md` with a revision row. The owner, on Linux: `seriousx sign-out`, then `seriousx`: the sign-in screen shows an address and a code; signing in on another device brings the console picker's heading; after `seriousx sign-out` and `seriousx` again, waiting past the code's lifetime, or signing in with "decline", shows the reason and "Get a new code", which gives a new code. Done when the owner reports these.

## Done when

- The tests of units 1 and 2 pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check of unit 4 is reported.
- T79 is ticked.
