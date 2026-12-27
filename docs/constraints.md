# Constraints

## Requirements

These decisions are fixed. Do not change one without asking the owner.

| # | Requirement |
|---|---|
| R1 | The client is written in Rust and is native. No browser runtime, no Electron, no embedded web view. |
| R2 | Linux and Windows are the main targets. Both must build and run from the same code. |
| R3 | macOS is a later target. The design must not block it. |
| R4 | The lowest added delay has priority over convenience. |
| R5 | Rendering uses Vulkan on Linux and Windows. |
| R6 | The first decoder uses Vulkan Video (hardware H.264 decode). |
| R7 | Fallback decoder order on Linux: libva first, FFmpeg second. Fallback decoders on Windows: Windows' own through Media Foundation first, FFmpeg second. |
| R8 | Fallback decoders and fallback renderers are not built in version 1. The first code must let them be added as new crates, without changes to other crates. |
| R9 | The client must not depend on other client apps. It may port logic from open-source libraries, with attribution. |
| R10 | Sign-in uses the Microsoft device code flow. The client never handles the password. |
| R11 | The client stores only the refresh token. It stores it in the operating system's credential store. |

## Name

- The project, its packages and its binary are named `seriousx`.
- Every frontend shows the name as "SeriousX".

## Licence

The project is licensed under `GPL-3.0-or-later`. Every crate declares that SPDX expression. The licence of each dependency and of each ported source must be compatible with it.

## Open questions

- R4 has no measurable target. Does the owner want a limit on the delay from "frame received" to "frame presented", for example one frame interval (16.7 ms at 60 frames per second)? Owner decides. Asked on 2026-12-10, not yet answered. Until then the client reports the measured delay and no test passes or fails on it.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-27 | Changed | R7: Windows' own decoder comes before FFmpeg on Windows, as the owner decided (#283). |
| 2026-12-10 | Created | Requirements R1 to R11 from the owner's handover, and the project name and licence the owner confirmed. |
