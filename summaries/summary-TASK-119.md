# T119: The delay overlay's key as a key binding

## Spec

[spec-TASK-119](../specs/spec-TASK-119.md)

## Work carried out

1. **Bindings.** `crates/app/src/key_bindings.rs`: the action `ShowOverlay`, "Show or hide the delay overlay", F3 by default; `KeyBindings.show_overlay`; `KeysError` is now only two actions on one binding, with a line for each pair; the fixed `OVERLAY_KEY` and its refusal are gone. `config.rs` and `config_edit.rs`: `show_overlay` in the `[keys]` table. Tests: each pair on one binding refused; the overlay matched from its binding; the key loads, is refused on another action's binding, and is removed at the default.
2. **Window.** `crates/app/src/play.rs`: the fixed F3 arm is gone; the action shows or hides the overlay.
3. **Documents.** `docs/features.md` with a revision row: the latency overlay and the settings window; the comment of `virtual_keys.rs`.

## Deviations from the spec

None.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 571 passed, 0 failed, 4 ignored (570 before; the overlay refusal's assertions replaced by the pair tests).
- The owner, on GNOME (Wayland): "all works". The log of the run that the agent started: two sessions and one save, with no warning or error; the refusals are not logged. Afterwards the file's `[keys]` table holds `show_overlay = "F2"`, the owner's binding. The log was deleted.

## Follow-up

None.
