# B22: Settings and Sign out move when the console list appears

## Source

- Bug: [B22](../tasks/bugs.md#b22-settings-and-sign-out-move-when-the-console-list-appears).
- Features served: [User interface](../docs/features.md#user-interface).
- The owner's choice on 2026-12-11: the buttons at the top right corner, on the line of the "Consoles" heading.

## Diagnosis

Confirmed by reading the code (see the bug).

## Fix

1. `crates/app/src/screens.rs`: the "Consoles" heading and the two buttons share one row; the buttons are right-aligned, "Settings" at the far right, so that the question of "Sign out" opens to its left and "Settings" does not move. The question, "Sign out" and "Cancel" read left to right in the right-to-left row.
2. Tests: drawn in a 1280 by 720 window, "Settings" and "Sign out" are at the same place while the consoles are listed, chosen (with a line naming why the last session ended) and refused; the question opens left of "Settings", which stays put, and reads left to right. The first test fails on the old layout.
3. `docs/features.md`.

## Done when

- The tests and the Windows and WSL checks pass.
- The owner sees the buttons stay put as the list appears.
