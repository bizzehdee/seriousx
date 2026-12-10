# Phase 7: Input (M6)

## Goal

Read the gamepad. Send input packets. Handle rumble. This phase delivers [Gamepad input and rumble](../docs/features.md#gamepad-input-and-rumble). The owner must run the acceptance test against the real console.

## Tasks

- [ ] T72: Decision record for the gamepad library: whether the SDL3 gamepad subsystem works beside `winit` or `gilrs` replaces it, with the version and licence of the library chosen.
- [ ] T73: Gamepad state in `input`: the buttons, sticks and triggers of the connected gamepad, and its connect and disconnect events.
- [ ] T74: Input packet encoding, ported from the reference code, with its `NOTICE` entry.
- [ ] T75: Input send: one packet on the input channel at each gamepad state change, without waiting for a video frame.
- [ ] T76: Rumble: decode the rumble messages from the console, ported from the reference code with its `NOTICE` entry, and play them on the gamepad.
- [ ] T77: Acceptance run: the owner navigates the console dashboard and plays a game with a controller. Needs the owner.

## Done when

- The owner can navigate the console dashboard and play a game with a controller.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Added | Tasks T72 to T77 drafted. |
| 2026-12-10 | Created | Goal and done conditions from milestone M6 of the owner's handover. |
