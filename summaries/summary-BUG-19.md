# B19: The window mode notice breaks over several lines

## Spec

[spec-BUG-19](../specs/spec-BUG-19.md)

## Work carried out

1. **Diagnosis.** A test lays the notice out with an `egui` context at 1280 by 720: after "Fill the screen", "Exclusive full screen" measured 44 points high against 28, two lines. Candidate 1 is confirmed: the area keeps the width of the notice before.
2. **Fix.** `mode_notice.rs`: the notice's label is `egui::Label::extend`, which does not wrap, so the area grows to the text. The test now passes: both names are one line.

## Deviations from the spec

- The spec was written after the test confirmed the cause, not before.

## Verification

- The new test failed before the fix (44 against 28) and passes after it.
- On Windows: 605 tests passed; in WSL: 633 tests passed; none failed; `cargo fmt`, `cargo clippy` with warnings as errors, and the build pass on both (with B18).

## Not verified

- The notice on the screen: the owner's check.
- The recording badge uses an area the same way, and its text grows from "● REC 59:59" to "● REC 1:00:00" after an hour; it was not changed, as no wrap was reported or tested there.

## Follow-up

None.
