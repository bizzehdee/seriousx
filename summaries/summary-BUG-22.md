# B22: Settings and Sign out move when the console list appears

## Spec

[spec-BUG-22](../specs/spec-BUG-22.md)

## Work carried out

1. **Layout.** `crates/app/src/screens.rs`: the "Consoles" heading, "Sign out" and "Settings" share one row, the buttons right-aligned with "Settings" at the far right; the old row below the list is gone. `sign_out_control` orders the question, "Sign out" and "Cancel" by the row's direction, so that they read left to right.
2. **Tests.** `settings_and_sign_out_stay_put_whatever_the_picker_shows` and `the_sign_out_question_opens_left_of_settings_and_reads_left_to_right` draw the picker with egui and find the buttons' text in its output.
3. **Docs.** `docs/features.md` (User interface).

## Deviations from the spec

- The spec was written after the fix, not before it: the owner chose the position, then the fix was made at once.

## Verification

- The first new test fails on the old layout and passes on the fix.
- Windows checks passed (629 tests); WSL checks passed (653 tests).

## Not verified

None. The owner ran the client and said the picker "Looks right".

## Follow-up

None.
