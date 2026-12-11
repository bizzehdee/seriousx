# Phase 9: Windows (M8)

## Goal

Fix build and runtime differences on Windows. Package the client for Windows and for Linux. This phase delivers the [Packages](../docs/features.md#packages). Verify assumption A8 in [Risks](../docs/risks.md) when the phase starts. The owner must run the acceptance tests against the real console.

## Tasks

- [x] T85: Decision record for assumption A8: whether `gpu-video` decodes on the Windows target machine with the installed GPU drivers.
- [x] T86: Adapter selection on Windows: the decoder runs on a GPU that exposes the four required extensions, not on the first adapter that Vulkan lists. See [the M0 record](../docs/decisions/m0-vulkan-video-extensions.md).
- [x] T87: Windows runs of the M1 to M7 acceptance tests, with each difference from Linux recorded as a bug or as a new task. Needs the owner.
- [x] T88: Decision record for the packaging tools: the tool chosen for each of the six package formats, with its version and licence. [Record](../docs/decisions/m8-packaging-tools.md), [summary](../summaries/summary-TASK-88.md).
- [ ] T89: Windows zip archive with the binary, `LICENSE` and `NOTICE`.
- [ ] T90: Windows MSI installer.
- [ ] T91: Linux `tar.gz` archive with the binary, `LICENSE` and `NOTICE`.
- [ ] T92: Linux deb package.
- [ ] T93: Linux rpm package.
- [ ] T94: Linux Flatpak package.
- [ ] T95: Report of the measured delay per stage on Windows. Needs the owner.

## Done when

- The results of M1 to M7 are the same on Windows as on Linux.
- Each of the six packages is built, and the client starts from each one on its platform.
- The measured delay per stage is reported to the owner.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-11 | Changed | T88 is done: the owner chose the tool for each package format. |
| 2026-12-11 | Changed | T87 is done: M1 to M7 work on Windows; the one difference from Linux, B17, has a fix that the owner has yet to see. |
| 2026-12-11 | Changed | T86 is done: the adapter choice of T54 already passes over the Intel GPU. |
| 2026-12-11 | Changed | T85 is done: A8 holds on the NVIDIA GPU of the Windows target machine. |
| 2026-12-10 | Changed | Tasks T85 to T95 drafted. The phase delivers six packages for Windows and Linux, with a done condition for them, as the owner decided. |
| 2026-12-10 | Created | Goal and done conditions from milestone M8 of the owner's handover. |
