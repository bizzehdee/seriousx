# T82: Sign-out control

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): a sign-out control that deletes the stored refresh token and returns to the sign-in screen.
- Features served: [User interface](../docs/features.md#user-interface) and [Sign-in and sign-out](../docs/features.md#sign-in-and-sign-out).
- The owner's choices, 2026-12-10: the control is on the console picker only; it asks for confirmation first.

## Scope

In scope:

- A "Sign out" button on the console picker, a confirmation in place, the sign-out itself through `TokenManager::sign_out`, and the sign-in screen after it.

Out of scope:

- Sign-out during a session: the session is ended first (T81).
- Revoking the refresh token at Microsoft, which `seriousx sign-out` does not do either.

## Units of work

1. **Flow.** In `crates/app/src/screens.rs`: the action `SignOut`, given on the picker while it lists, lets the user choose, or shows a failure, and not while a session starts; it leads to a new screen `SigningOut` and the job `SignOut`. After the job: the sign-in screen, asking for a new code at once; when the stored sign-in could not be deleted, with a note that it is still stored and that the next start signs in with it. Tests: each transition. Done when they pass.
2. **Screen.** Below the picker, a "Sign out" button. A click shows in its place "Sign out? The next sign-in needs a code." with "Sign out" and "Cancel"; only that "Sign out" gives the action, and "Cancel" puts the button back. `SigningOut` shows "Signing out". Done when the workspace checks pass.
3. **Job.** In `crates/app/src/play.rs`: the job `SignOut` runs `TokenManager::sign_out`, which drops every token held and deletes the stored one; a job that was running, such as the console list, is dropped. The outcome is logged with no token. Done when the workspace checks pass.
4. **Documents and owner check.** `docs/features.md`, with a revision row. The owner, on Linux, signed in, in `seriousx`: "Sign out" asks; "Cancel" puts the button back and changes nothing; "Sign out" in the confirmation shows the sign-in screen with a new code. Closing the window and running `seriousx` again shows the sign-in screen, so no sign-in is stored. Signing in again leads to the picker. Done when the owner reports these.

## Done when

- The tests of unit 1 pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check of unit 4 is reported.
- T82 is ticked.
