# T74: Input packet encoding

## Source

- Phase document: [Phase 7](../tasks/task_phase_7.md).
- [Protocol](../docs/protocol.md#input): "Port the binary input packet format from the reference code."
- The reference: `src/channel/input/packet.ts` (`setData`, `_writeGamepadData`, `toBuffer`, `_normalizeAxisValue`, `_normalizeTriggerValue`) and `src/channel/input/queue.ts` (`getSequenceNum`), commit `a6511a64`, archived.

## Scope

In scope:

- `GamepadState` and `Button` in `input`: the 15 buttons, two sticks from -1 to 1 with up as positive, and two triggers from 0 to 1.
- `InputPacketWriter`: the gamepad report. A 14-byte header (the report type as 16 bits, the sequence as 32 bits, the milliseconds since the session's start as a 64-bit float, each little-endian), then the number of gamepads, then 23 bytes for each: the index, the button mask, the four stick axes as signed 16-bit values, the two triggers as unsigned 16-bit values, and the two fixed physicality words, the second of them big-endian as in the reference.
- The sequence starts at 1 and counts up, as in the reference; the handshake's metadata packet has 0.
- A `NOTICE` entry for the port.

Out of scope:

- Reading a gamepad (T73). Sending (T75). Rumble (T76). Keyboard and mouse (T107, T108).

## Design

- The reference reads browser gamepads, whose stick Y axes are positive downwards, and sends them inverted. `GamepadState` holds up as positive, so the encoder writes Y as it is. T73 makes `gilrs`'s values fit.
- The dead zone belongs to reading (T73), as in the reference, not to the encoder.
- Values outside the range are limited, as in the reference.

## Done when

- Tests: a known state gives the bytes worked out by hand from the reference; full and over-full axes and triggers are limited; the sequence counts up from 1; two gamepads give two frames; no gamepad gives no packet.
- The checks pass on Windows and on Linux.
