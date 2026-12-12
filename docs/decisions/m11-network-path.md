# M11: The network path

T154 looked for time to gain on the network path, measured against [the baseline](m11-baseline.md) on the Linux target machine, as the owner decided on 2026-12-12. No change was kept: the figures below show that the path costs little, and each candidate is left with its reason.

## How the path runs

One thread, `seriousx draw`, runs one `tokio` runtime that reads the UDP socket, hands each packet to `str0m`, decodes, presents and runs the UI (`crates/transport/src/webrtc.rs`, `crates/app/src/live_session.rs`). While it decodes, presents or runs the UI, the socket is not read. The overlay's "frame received" instant is when the client reads the frame's last packet, so a packet's wait in the socket is in no stage of the overlay or the baseline. `str0m`'s depacketised frame is moved, not copied, into `EncodedVideoFrame`, so the path makes no copy of a frame of its own.

## What is measured

`seriousx play --measure` gives, since T154 (`crates/transport/src/socket_measure.rs`):

- **Unread between two reads**: each stretch from the return of `next_event`, or the drop of its future when the session loop's other branch wins, to its next call. A packet that arrives in a stretch waits at most that long before the client reads it. Counted in steps of 10 µs up to 250 ms; each percentile is the upper edge of its step. The share is the stretches' sum over the time from the first to the last.
- **Handling a packet**: from `recv_from`'s return to the end of `str0m`'s `handle_input` for it, in steps of 1 µs.
- **Socket receive buffer**: `SO_RCVBUF` as the system reports it. The client does not set it, so on Linux it is `/proc/sys/net/core/rmem_default`; the packets and the kernel's bookkeeping for each share it (`socket(7)`).

It does not use the kernel's arrival timestamps, as the owner decided, so it bounds each packet's wait but does not give it.

## Linux target machine

Run on 2026-12-12 at commit f8862fe, release build, the machine of the baseline: one session of 181.9 s with moving video, `seriousx --verbose play --measure` without `--console`. 10,900 frames received, none after a gap, and 10,900 shown, 59.9 a second. The stream was about 27 Mbit/s, the bitrate of the baseline's run. The run was shorter than the 5 minutes of the baseline's method; the owner kept it, as its stage figures match the baseline's.

| Socket, µs | Median | 95th | 99th | Maximum |
|---|---|---|---|---|
| Unread between two reads | 90 | 420 | 500 | 7,827 |
| Handling a packet | 2 | 6 | 10 | 158 |

- Unread 2.5% of the time. Receive buffer: 212,992 bytes, the machine's `rmem_default`; its `rmem_max` is 4,194,304.
- The rest, against the baseline: decode 0.15, 0.20, 0.25, 7.55 ms; present 0.30, 0.35, 0.40, 1.90 ms; total 0.40, 0.45, 0.60, 7.83 ms; GPU drawing 0.10, 0.11, 0.12, 0.26 ms; processor 6% of one core, `seriousx draw` 4.9%; memory 104 MB at most.

The longest unread stretch, 7.8 ms, is as long as the longest decode, 7.55 ms, with the present after it: the thread was decoding.

## The candidates

- **Reading the socket on its own thread.** Not built: the owner decided on 2026-12-12 from these figures. A packet waits unread at most 0.5 ms in 99 stretches of 100, and a frame whose last packet arrives during a decode still waits for that decode on the draw thread, so a thread of its own would gain at most about 0.5 ms for packets that arrive mid-frame. Handling a packet, 2 µs at the median, is too little to move elsewhere.
- **A larger receive buffer.** Left as it is, by the rule of T154's spec: the longest stretch, 7.8 ms at about 27 Mbit/s, is about 26 KB of packets, under half of the 212,992 bytes even if the kernel's bookkeeping for each packet doubles it. A stall long enough to fill the buffer, such as B21's, would need a far longer stretch than any measured here.
- **Reading every waiting packet on each wake.** Dropped: `str0m` 0.26.0 requires each change of its state, `handle_input` among them, to be followed by draining `poll_output` before the next ("The single-mutation invariant", `src/lib.rs`), so several packets cannot be handed to it between polls.

## Found on the way

The same `str0m` rule covers each send on a data channel and each keyframe request. The handshake sends up to four messages in a row (`crates/transport/src/handshake.rs`), and the gamepad link can send two input packets in a row (`crates/app/src/gamepad_link.rs`), with no drain between them. No harm is known: sessions start, stream and take input. The owner decided on 2026-12-12 to leave it, noted here.

## Result

On Linux the network path adds little: a packet waits unread at most 0.5 ms in 99 stretches of 100, and is handled in about 2 µs. No candidate was kept, so the baseline's figures stand. Windows is to come, with the baseline's run there.
