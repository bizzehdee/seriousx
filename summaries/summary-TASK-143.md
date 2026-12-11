# T143: The latency overlay starts hidden

## Spec

[spec-TASK-143](../specs/spec-TASK-143.md)

## Work carried out

1. `crates/app/src/play.rs`: the window no longer turns the overlay on when it opens; the key shows it.
2. `docs/features.md`.

## Deviations from the spec

- The spec was written after the change: the owner asked for it while T141 was being built.

## Verification

- Windows checks passed (636 tests); WSL checks passed (660 tests).

## Not verified

- The owner's view: no overlay until F3.

## Follow-up

None.
