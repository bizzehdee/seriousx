# T72 summary: decision record for the gamepad library

Spec: [spec-TASK-72](../specs/spec-TASK-72.md). Finished on 2026-12-10.

## What was done

- [Gamepad desk check](../docs/decisions/m6-gamepad-desk-check.md): what the reference sends and receives on the input channel, SDL3 against `gilrs`, the size of `gilrs`'s tree, advisories, the development machines, and the owner's decisions.
- The reference's `src/input/gamepad.ts` and `src/input/mousekeyboard.ts` at the archived commit are archived; `control.ts` in the archive was compared with the commit and matches apart from line ends. The advisory query is archived. Both are indexed.
- [Stack](../docs/stack.md) names `gilrs`.

## Checks

A record has no test. The figures come from `cargo info`, the crates.io and GitLab APIs, OSV, and `cargo tree` in a copy of the workspace.

## Deviations from the spec

- The spec named the choice of library; the owner also decided when input is sent, which the record holds.

## Not verified

- SDL3 packages on Ubuntu 24.04, and whether Windows.Gaming.Input gives input to a window without the focus.
