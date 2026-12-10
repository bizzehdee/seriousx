# T81: Stream view

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): the video with the latency overlay, a control that ends the session, and the reason when a session ends.
- Features served: [User interface](../docs/features.md#user-interface).
- Decision record: [M7 UI structure](../docs/decisions/m7-ui-structure.md): one window, the picker again when a session ends.
- The owner's choices, 2026-12-10: the control is a bar at the top of the video with "End session", shown when the mouse moves over the window and hidden after a few seconds still, and never while keyboard and mouse hold the pointer for the console; after a session ends, the picker shows the consoles and starts none, also when there is one; the reason is one plain line on the picker, and none when the user ended the session.

## Scope

In scope:

- In a session started from the UI: the bar and its "End session" button; the video and the latency overlay as today.
- The picker after a session: the reason the session ended, and no session started without a choice.

Out of scope:

- `seriousx play`, which shows no bar and works as before.
- The loading screen (T121) and the stages of a session start (T118).

## Units of work

1. **Flow.** In `crates/app/src/screens.rs`: the picker's screen carries how the last session ended, if one did: ended by the user, or failed with a reason. After a session, the consoles are listed and shown to choose from, also when there is one; the reason stays through "Try again" and goes when a console is chosen. Right after the sign-in, one console is still started without asking. Tests: each of these transitions. Done when they pass.
2. **Reasons.** A function from the error that ended a session to one plain sentence, in a new module `crates/app/src/session_end.rs`: the session could not be started; the session did not become ready; the connection to the console failed; the streaming service did not answer; the console gave no network address that the client can use; the video could not be shown; otherwise, the session failed. The sentence names no console, address or code. The error itself is logged, as today. Tests: one for each sentence that a test can build an error for. Done when they pass.
3. **Bar.** In a new module `crates/app/src/stream_bar.rs`: a pure function says whether the bar is shown, from the time the pointer last moved, the time now, whether the pointer is over the bar, and whether keyboard and mouse hold the pointer, with the bar shown for 3 seconds after a move; and the bar's drawing, which gives whether "End session" was clicked. Tests: the function's cases. In `play.rs`: the window thread shares whether it holds the pointer through `WindowState`, and does not send to the console a mouse click that `egui` takes; the latency overlay takes no clicks; a session started from the UI draws the bar over each picture, and a click on "End session" ends the session as the window's close does, but leads back to the picker. Done when the workspace checks pass.
4. **Documents and owner check.** `docs/features.md`, with a revision row. The owner, on Linux: in a session started with `seriousx`, moving the mouse shows the bar, which hides after a few seconds still; "End session" ends the session and shows the picker with the console and no reason, and starts nothing; a click on the console starts a new session; with keyboard and mouse chosen, the bar does not show while the pointer is held, and a click on "End session" is not sent to the console. Done when the owner reports these.

## Done when

- The tests of units 1 to 3 pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check of unit 4 is reported.
- T81 is ticked.
