# Tasks

Phase `n` is milestone `M(n-1)` of the owner's handover. The plan documents refer to milestones by their `M` label.

## Phases

| Phase | Goal | Status | Document |
|---|---|---|---|
| 1 | M0 Foundation: the workspace, the automated builds and the Vulkan Video check. | in progress | [Phase 1](tasks/task_phase_1.md) |
| 2 | M1 Sign-in: device code flow, token chain and credential storage. | in progress | [Phase 2](tasks/task_phase_2.md) |
| 3 | M2 Signalling: console list and session start. | in progress | [Phase 3](tasks/task_phase_3.md) |
| 4 | M3 Transport without a window: WebRTC connection and H.264 frames written to a file. | done | [Phase 4](tasks/task_phase_4.md) |
| 5 | M4 Decode and render: live video in a window on Linux. | done | [Phase 5](tasks/task_phase_5.md) |
| 6 | M5 Audio: Opus audio in sync with the video. | in progress | [Phase 6](tasks/task_phase_6.md) |
| 7 | M6 Input: gamepad, keyboard and mouse input, and rumble. | done | [Phase 7](tasks/task_phase_7.md) |
| 8 | M7 UI: sign-in screen, console picker, stream view, settings window, window modes and sign-out. | done | [Phase 8](tasks/task_phase_8.md) |
| 9 | M8 Windows: the same behaviour on Windows, and packages for Windows and Linux. | in progress | [Phase 9](tasks/task_phase_9.md) |
| 10 | M9 Stability: reconnect, recovery and error messages, software decoding and rendering, and the highest stream resolution. | in progress | [Phase 10](tasks/task_phase_10.md) |
| 11 | M10 Own controller input: a second controller input system on each system's interfaces, chosen by a setting beside `gilrs`. | planned | [Phase 11](tasks/task_phase_11.md) |
| 12 | M11 Optimisation pass: less delay, processor and GPU use, and failure across the project's own code, and crates replaced with code made for this project. | planned | [Phase 12](tasks/task_phase_12.md) |

Bugs: [tasks/bugs.md](tasks/bugs.md)

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-11 | Added | Phase 12 (M11): an optimisation pass, as the owner asked. |
| 2026-12-11 | Added | Phase 11 (M10): an own controller input system, as the owner asked after T122. Phase 10 is in progress. Two revision rows that sat in the phase table are moved here. |
| 2026-12-11 | Changed | Phase 8 is done: T84, the last task, passed in the owner's run on Windows. |
| 2026-12-11 | Changed | The goal of phase 10 names the software decoder and renderer and the stream resolution the owner added. |
| 2026-12-11 | Changed | Phase 9 is in progress. |
| 2026-12-10 | Changed | Phase 8 is in progress. |
| 2026-12-10 | Changed | Phase 7 is done: T115, the last task, was accepted by the owner. |
| 2026-12-10 | Changed | Phase 5 is done: T63 and T64 passed on Linux. |
| 2026-12-10 | Changed | Phase 7 is in progress. |
| 2026-12-10 | Changed | Phase 6 is in progress. |
| 2026-12-10 | Changed | The goals of phases 7 and 8 name the features the owner added. |
| 2026-12-10 | Changed | Phase 5 is in progress: T47 to T51 are done. |
| 2026-12-10 | Changed | Phase 4 is done again: T105 is done. |
| 2026-12-10 | Changed | Phase 4 is in progress again: T105 was added, as the owner asked. |
| 2026-12-10 | Changed | Phase 4 is done. The owner played the recorded video in VLC, not `ffplay`. |
| 2026-12-10 | Changed | Phase 4 is in progress. |
| 2026-12-10 | Changed | Phase 3 is in progress. |
| 2026-12-10 | Changed | Phase 9 delivers packages for Windows and Linux, not one Windows package. |
| 2026-12-10 | Created | Ten phases, one per milestone M0 to M9 of the owner's handover, in the handover's order. |
