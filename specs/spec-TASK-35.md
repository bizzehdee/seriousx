# T35: `str0m` transport driver

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- [Architecture](../docs/architecture.md): the data path without a queue, and the `Transport` trait of T34.
- [The `str0m` desk check](../docs/decisions/m3-str0m-desk-check.md#what-the-driver-needs-from-the-release).

## Scope

In scope, in `crates/transport`:

- `WebRtcTransport`, which implements `Transport` with `str0m`.
- One loop, inside `next_event`, that owns the UDP socket and the timers. It sends what `str0m` wants sent, hands `str0m` each packet and each timeout, and returns the first event that the caller has a use for.
- The address of the client's own candidate.

Out of scope:

- IPv6 for the client's own socket. A STUN or TURN server; the reference uses none.
- Reconnecting after a lost connection (phase 10).

## Design

- **No queue.** A packet goes from the socket into `str0m` in the same loop pass. An event leaves `next_event` as its return value.
- **Safe to cancel.** The only waits are the socket read and the timer. Sending uses a call that does not wait; a packet that the socket cannot take at once is dropped.
- **One socket**, bound to every IPv4 interface. The candidate names the address of the default route, found by asking the operating system which interface it would use; no packet is sent for this.

## Done when

- A test on the loopback interface connects the transport to a second `str0m` peer, on Windows and Linux.
