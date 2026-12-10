# T82: Sign-out control

## Spec

[spec-TASK-82](../specs/spec-TASK-82.md)

## Work carried out

1. **Flow.** `crates/app/src/screens.rs`: the screen `SigningOut`, the job `SignOut`, the action `SignOut`, taken on the picker in every stage but `Starting`, and `after_sign_out`, which leads to the sign-in screen asking for a new code, with the note `NOT_DELETED` when the stored sign-in could not be deleted. Three tests.
2. **Screen.** `sign_out_control`: a "Sign out" button below the picker that shows, in its place, "Sign out? The next sign-in needs a code." with "Sign out" and "Cancel", kept in `egui`'s temporary memory; only the confirmation gives the action. `SigningOut` shows "Signing out".
3. **Job.** `crates/app/src/play.rs`: `Job::SignOut` runs `TokenManager::sign_out`; a running job is dropped when the new one starts; the outcome is logged as "signed out", or as a warning with the store's error.
4. **Documents.** `docs/features.md`: the user interface and the sign-in and sign-out sections, with a revision row.

## Deviations from the spec

- The owner reported the check: "Cancel" cancelled the sign-out, and signing out and back in led through to the game. The log of the run shows the stored sign-in used, a session ended by the user, the consoles listed, "signed out", and a new device code issued, with no warning or error.
- The owner's report does not say how the next start was made; that it showed the sign-in screen follows from the owner signing in again, and is not otherwise checked.
- The path where the stored sign-in cannot be deleted is tested only through `after_sign_out`, not run.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 467 passed, 0 failed, 4 ignored (464 before; 3 new).

## Follow-up

None.
