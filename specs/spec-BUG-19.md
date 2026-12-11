# B19: The window mode notice breaks over several lines

## Source

- Bug: B19 in [Bugs](../tasks/bugs.md).

## Diagnosis

Candidate 1, tested first by a test that lays the notice out with `egui`: an `egui::Area` keeps the size it measured on the frame before, and lays the next text out within that width, so a longer name after a shorter one wraps.

## Behaviour

- The notice's label does not wrap (`egui::Label::extend`), so the area grows to the text.

## Units of work

1. **Fix.** `mode_notice.rs`. Test: "Exclusive full screen" after "Fill the screen" has the height of one line. Done when the test fails before the fix and passes after it, and the checks pass.

## Done when

- The checks pass, and the owner reports a notice on one line.
