# T56: `--decoder`, `--renderer` and `--present-mode`

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Features](../docs/features.md#backend-selection-and-manual-override).
- The owner's decision of 2026-12-10: the present mode is an option, with "no tearing" as the default.

## Scope

In scope:

- Options of `seriousx play`:
  - `--decoder <name>` and `--renderer <name>`: passed to the selection of T55, which tries only the named backend.
  - `--present-mode <no-tearing|vsync|mailbox|immediate>`: `no-tearing` by default.
- [Features](../docs/features.md) gains `seriousx play` in the command-line tool.

Out of scope:

- Storing the options in the configuration file (T111).

## Done when

- Tests: the three options parse; the present mode is `no-tearing` without the option; an unknown present mode is refused by the parser.
- By hand on Windows: `seriousx play --decoder=no-such-decoder` ends with the list of decoder names; `--present-mode=immediate` shows in the log as the mode used.
- The checks pass on Windows and on Linux.
