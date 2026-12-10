# T45: Decision records for A4, A5 and A10 against the console

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- [Risks](../docs/risks.md): assumptions A4, A5, A6 and A10.
- The owner's run of `seriousx record --output screen.h264 --verbose` on 2026-12-10, whose output the owner pasted, and the file it wrote.

## Scope

In scope:

- A record of what the run shows for A4, A5 and A6: the connection, the data channels and the handshake with a real console.
- A record for A10 with the measured data rate, and what the recorded file holds: its profile, its size in pixels and its keyframes.
- The assumption notes in [Risks](../docs/risks.md), and what the run adds to [Protocol](../docs/protocol.md).
- A `.gitignore` rule for video files, so that a recording of the console screen cannot be committed by mistake.

Out of scope:

- Whether the file shows the console screen in `ffplay`. That is the owner's check, T46.
- The fixtures of T44. The run kept no SDP and no candidate.

## Privacy

The records hold no console name, server ID, token, network address or session description. The video file is read on the owner's machine only and is not committed.

## Done when

- The records exist and name what the run does not settle.
- No code changes, so no test is run for this task.
