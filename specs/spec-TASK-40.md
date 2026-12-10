# T40: Handshake on the control channel and on the input channel

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- [The extract](../research/extracts/xbox-xcloud-player-transport.md#5-the-handshakes): `src/channel/message.ts`, `src/channel/control.ts`, `src/channel/input.ts` and `src/channel/input/packet.ts` of `xbox-xcloud-player` at commit `a6511a645736f4988f77323284c6f0f36bf93aef`.
- The owner's approval of 2026-12-10: the `uuid` crate for the message IDs.

## Scope

In scope, in `crates/transport`:

- A `Handshake` that reads the events of any `Transport` and sends what the reference sends:
  1. on the `message` channel, when it opens: the `Handshake` message;
  2. after the console's `HandshakeAck`: the authorisation request and the two gamepad messages on `control`, the client metadata packet on `input`, and the six configuration messages on `message`.
- The keyframe request of the control channel and its interval, for the loop of T43.
- A `NOTICE` entry.

Out of scope:

- The timer for the keyframe request (T43).
- Later messages of the console: the disconnect request and the message dialog. They are logged by type and target, and not answered.
- Gamepad state, rumble and the other input packets (phase 7).

## Design

- The handshake works on the `Transport` trait, not on `str0m`, so it is tested with a test double.
- **Order.** The reference sends on `control` and `input` as soon as the acknowledgement arrives, and drops a message when its channel is not open. The client waits until the acknowledgement is in and both channels are open, and then sends everything once.
- **Key order.** Every JSON text keeps the key order of the reference; see [the learning](../.learnings/serde-json-value-sorts-keys.md).

## Security

- The handshake ID, the access key and the install ID are fixed values of the reference. Each is one constant in one file. They are public and identify the reference client, not the user.
- A message of the console is parsed as JSON with a size limit. Its content is never logged.

## Done when

- Unit tests pass on Windows and Linux for: the first message, the full sequence after the acknowledgement with its exact texts, the wait for the two channels, no second send, and messages that are not an acknowledgement.
