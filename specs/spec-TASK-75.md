# T75: Input send

## Source

- Phase document: [Phase 7](../tasks/task_phase_7.md).
- [Protocol](../docs/protocol.md#input): "Send a packet when the gamepad state changes. Do not wait for the next video frame." The owner confirmed this on 2026-12-10 ([gamepad desk check](../docs/decisions/m6-gamepad-desk-check.md#decision)).
- The reference announces a gamepad with `gamepadChanged` on the control channel (`src/channel/control.ts`, `sendGamepadState`).

## Scope

In scope:

- `play` reads the gamepad on a thread of its own and gives each change to the session loop through a channel.
- The session loop announces the gamepad on the control channel as index 0 when one is connected, withdraws it when it goes, and sends each new state on the input channel at once. Changes before the handshake is complete wait for it; only the newest state is kept.
- `gamepad_changed` of `transport` is public, for the loop.
- Without gamepad support, the session goes on without a gamepad, with a warning.

Out of scope:

- Rumble (T76). Several gamepads, and the choice of one (T109).

## Done when

- Tests with the scripted transport: a connected gamepad with A pressed is announced after the handshake's own two messages and its state reaches the input channel with A's bit; a gamepad that goes is withdrawn.
- By the owner: the console answers the gamepad in `seriousx play`.
- The checks pass on Windows, and on Linux once `libudev-dev` is installed.
