# T122: Decision record for an own controller layer in place of `gilrs`

## Spec

[spec-TASK-122](../specs/spec-TASK-122.md)

## Work carried out

1. **What `gilrs` does.** Read `gilrs` 0.11.2 and `gilrs-core` 0.6.8 in the `cargo` registry: SDL's controller database bundled (859 Windows and 717 Linux entries); no guide button on Windows; the trigger motors set to 0; an 8 ms sleep in its Windows event thread; `epoll` on Linux; no unsafe code on Windows, 56 uses on Linux.
2. **Each path.** Microsoft Learn on Windows.Gaming.Input, XInput, GameInput, its redistributable and the Game Bar; the GameInput redistributable's licence; SDL's use of `XInputGetStateEx` and its gamepad header; the Linux `xpad` and `hid-microsoft` drivers and the `hidraw` document. Archived in `research/sources/t122-controllers-2026-12-11/` and indexed. On this laptop, `GameInput.dll` 0.2309 and `xinput1_4.dll` are part of Windows.
3. **Record.** `docs/decisions/m9-controller-layer.md`: what the client needs, what `gilrs` leaves out, a table for each system's paths and SDL3, the options weighed on the owner's two criteria, and the owner's direction.

## Deviations from the spec

- The spec was written after the research began.
- The owner gave two criteria during the work (low latency, maximum compatibility), then ruled out a like-for-like library: SDL3 stays in the record as researched, and the suggestion moved from B (keep `gilrs` and add Xbox extras) to C (an own layer on the systems' interfaces, with SDL's controller database as a data file).

## Verification

- The facts are from the archived sources and the registry's source; each is cited in the record.

## Not verified

- `XInputGetStateEx`'s guide button on this laptop, with the Game Bar setting on and off; whether `RawGameController` shows the guide button; every delay, which is read from code, not measured; GameInput v0's guide callback; the Xbox Wireless Adapter on Linux.

## Follow-up

- The owner decides whether to build C; if so, it becomes a phase of tasks, starting with a probe of `XInputGetStateEx` and the delays on the owner's controller.
