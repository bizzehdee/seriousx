# B7: The controller's triggers do nothing

## Spec

[spec-BUG-7](../specs/spec-BUG-7.md)

## Work carried out

- Diagnosis by elimination, with a probe built in `target/` and kept out of the repository: `gilrs` maps the owner's "Generic X-Box pad" with its own driver mapping, so the triggers are the axes `LeftZ` and `RightZ` and the pad has no trigger buttons. From `gilrs`'s source, an axis has no value until its first event.
- `crates/input/src/gamepads.rs`: `Reading::amount` gives `None` when the pad has no such button, and `Reading::known_axis` gives an axis's value once it has one. `trigger` reads a trigger from its button when the pad has one, and otherwise from its axis as `(value + 1) / 2`; no value reads 0, and an amount below `TRIGGER_REST` (0.01) reads 0.
- Four regression tests: the axes are read when the pad has no trigger buttons; the buttons are read over the axes when the pad has them; an axis with no value yet reads 0; a released axis reads 0.
- `.learnings/gilrs-driver-mapping-on-linux.md`, with its index row.
- `docs/features.md`: the gamepad section's status, with a revision row.

## Deviations from the spec

- The regression tests were not run against the code before the fix: the `Reading` interface changed with it, so the old code does not compile against them.
- The owner's check is partly reported. Reported: the triggers "seem better", and the left trigger works held with A; a probe saw the left trigger's axis move. Not reported: that each trigger acts by degrees, and that an untouched trigger does nothing.
- The owner's check found a second fault, recorded as B8: X and Y arrive swapped on this pad. The owner chose to fix it with T120's remapping.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 454 passed, 0 failed, 4 ignored (450 before; 4 new). The count includes T80's uncommitted tests in the working tree.

## Follow-up

- B8, through T120.
