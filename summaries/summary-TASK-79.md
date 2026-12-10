# T79: Sign-in screen

## Spec

[spec-TASK-79](../specs/spec-TASK-79.md)

## Work carried out

1. **Flow.** `crates/app/src/screens.rs` gives the sign-in screen a note and a stage (requesting, waiting, failed with a reason), and pure functions for the next screen and job after the check, the code request, the wait and the "Get a new code" action, with the reasons of a failure.
2. **Screen.** The address and the code come from `TokenManager::state()` while it is `AwaitingUser`, the code at 48 points and the address at 24, with the minutes left. Neither is logged.
3. **Loop.** `run_screens` in `play.rs` runs one job at a time (the check, the request, the wait) beside the window's input, draws again every 10 seconds while a code waits, and moves the device code into the wait's job only.
4. **Documents.** `docs/features.md`, with a revision row.

## Deviations from the spec

- The spec linked a "Sign-in" heading of `docs/features.md`; the heading is "Sign-in and sign-out", and the link was corrected with this work.
- `app` gains `reqwest` as a development dependency, to build the network failure for the test of its reason. It is in the workspace already; `Cargo.lock` gains one line and no package.
- The owner's check covered the sign-in, not the failure path: declining, or waiting past the code's lifetime, and "Get a new code" were not tried in the window. Their screens and transitions are covered by tests only.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 442 passed, 0 failed, 4 ignored (436 before; 3 tests of the old screen replaced by 9).
- The owner, on Linux: after `seriousx sign-out`, `seriousx` showed the sign-in screen, and the owner signed in from it. `seriousx sign-in` afterwards reported "Signed in with the stored sign-in. No code is needed."

## Follow-up

None.
