# T143: The latency overlay starts hidden

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). The owner asked on 2026-12-11, during T141: "F3 overlay should be off by default too, while we are working on the overlay".

## Behaviour

- The overlay is hidden when the window opens; its key (F3 by default) shows and hides it as before. Nothing is stored.

## Units of work

1. `crates/app/src/play.rs`: the window no longer turns the overlay on when it opens.
2. `docs/features.md`.

## Done when

- The checks pass on Windows and WSL; the owner sees no overlay until F3.
