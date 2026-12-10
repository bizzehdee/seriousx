# B6: The console does nothing with the mouse

## Source

- Bug: B6 in [tasks/bugs.md](../tasks/bugs.md), reported by the owner on 2026-12-10.
- Feature: [Keyboard and mouse input](../docs/features.md#keyboard-and-mouse-input). Decision record: [M6 keyboard and mouse](../docs/decisions/m6-keyboard-mouse.md).

## Scope

In scope: finding which of the bug's candidates holds, by evidence, and then fixing the client if the fault is the client's. Out of scope: the wheel; an absolute pointer, unless the diagnosis points to it.

## Units of work

1. **Is the dashboard a valid test?** (candidate 1). The owner plugs a USB mouse into the console and reports whether the dashboard shows a pointer or reacts, and whether Microsoft Edge on the console does. Then, in a session with keyboard and mouse chosen, the owner opens Edge on the console and moves and clicks the mouse. If Edge's pointer follows the stream's mouse, the frames work and the fault is not the client's. Done when the owner reports these.
2. **Narrow down the rest** (candidates 2 to 5), only if unit 1 shows that a mouse plugged into the console works where the stream's does not. Each candidate is tested on its own, named before the change, in a throwaway build on a branch that is never merged: for candidate 2, the capabilities message with a mouse declared, in a form taken from a source, not guessed; for candidate 3, the relative byte set to 1; for candidate 4, the mouse attached at its own index. A form with no source is put to the owner before it is tried. Done when one candidate is confirmed or all are ruled out.
3. **Fix and record.** If the fault is the client's: a regression test that fails before the fix, the fix, and the owner's check. The diagnosis goes into B6, the decision record and the learning `console-ignores-mouse-on-dashboard.md`, which is corrected or retired. Done when the tests pass and the owner's check is reported, or, if the fault is not the client's, when the evidence is recorded and the bug closed.

## Done when

- The diagnosis in B6 names the confirmed candidate, with its evidence.
- Any fix has a regression test, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
