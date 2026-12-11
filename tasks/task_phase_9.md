# Phase 9: Windows (M8)

## Goal

Fix build and runtime differences on Windows. Package the client for Windows and for Linux. This phase delivers the [Packages](../docs/features.md#packages). Verify assumption A8 in [Risks](../docs/risks.md) when the phase starts. The owner must run the acceptance tests against the real console.

## Tasks

- [x] T85: Decision record for assumption A8: whether `gpu-video` decodes on the Windows target machine with the installed GPU drivers.
- [x] T86: Adapter selection on Windows: the decoder runs on a GPU that exposes the four required extensions, not on the first adapter that Vulkan lists. See [the M0 record](../docs/decisions/m0-vulkan-video-extensions.md).
- [x] T87: Windows runs of the M1 to M7 acceptance tests, with each difference from Linux recorded as a bug or as a new task. Needs the owner.
- [x] T88: Decision record for the packaging tools: the tool chosen for each of the six package formats, with its version and licence. [Record](../docs/decisions/m8-packaging-tools.md), [summary](../summaries/summary-TASK-88.md).
- [x] T89: Windows zip archive with the binary, `LICENSE` and `NOTICE`. [Summary](../summaries/summary-TASK-89.md)
- [x] T90: Windows MSI installer. [Summary](../summaries/summary-TASK-90.md)
- [x] T91: Linux `tar.gz` archive with the binary, `LICENSE` and `NOTICE`. [Summary](../summaries/summary-TASK-91.md)
- [x] T92: Linux deb package. [Summary](../summaries/summary-TASK-92.md)
- [x] T93: Linux rpm package. [Summary](../summaries/summary-TASK-93.md)
- [ ] T94: Linux Flatpak package, built from source as Flathub builds it: a manifest for the application ID `com.bizzeh.seriousx` with the crates vendored by `flatpak-cargo-generator`, an AppStream metainfo file, a desktop file and an icon. It builds locally with `flatpak-builder`. Blocked until Flathub's Rust extension for the runtime reaches the workspace's Rust version, as the owner chose.
- [x] T95: Report of the measured delay per stage on Windows. Needs the owner. [Summary](../summaries/summary-TASK-95.md)
- [x] T136: Release workflow: a push of a tag `release/X.Y.Z` starts it; it sets the version X.Y.Z in the workspace, builds on Linux and on Windows, makes the zip, MSI, `tar.gz`, deb and rpm packages of T89 to T93, creates the GitHub release for the tag, or, when it exists, removes its packages, and attaches the five new ones. The Flatpak is not attached. The owner asked for it. [Summary](../summaries/summary-TASK-136.md)
- [ ] T137: Flathub submission of `com.bizzeh.seriousx`, from T94's manifest: the proof that the owner controls `bizzeh.com`, and the first submission, which Flathub reviews. Needs the owner.
- [ ] T138: Flathub updates: the Flathub manifest watches the tags `release/X.Y.Z` with Flathub's update checker (`x-checker-data`), whose bot opens the update pull request, as the owner chose. No secret in this repository.

## Done when

- The results of M1 to M7 are the same on Windows as on Linux.
- Each of the six packages is built, and the client starts from each one on its platform.
- A tag `release/X.Y.Z` makes a GitHub release with the five packages other than the Flatpak, at version X.Y.Z.
- The Flatpak is on Flathub, or waits only for Flathub's Rust.
- The measured delay per stage is reported to the owner.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-11 | Changed | T95 is done: the delay per stage on Windows. |
| 2026-12-11 | Changed | T136 is done: the release workflow, not yet run. |
| 2026-12-11 | Changed | T90 is done: the Windows MSI installer. |
| 2026-12-11 | Changed | T93 is done: the Linux rpm package. |
| 2026-12-11 | Changed | T92 is done: the Linux deb package. |
| 2026-12-11 | Changed | T91 is done: the Linux `tar.gz` archive. |
| 2026-12-11 | Changed | T89 is done: the Windows zip archive. |
| 2026-12-11 | Added | T136 to T138: the release workflow and Flathub, as the owner asked; T94 builds from source for Flathub. |
| 2026-12-11 | Changed | T88 is done: the owner chose the tool for each package format. |
| 2026-12-11 | Changed | T87 is done: M1 to M7 work on Windows; the one difference from Linux, B17, has a fix that the owner has yet to see. |
| 2026-12-11 | Changed | T86 is done: the adapter choice of T54 already passes over the Intel GPU. |
| 2026-12-11 | Changed | T85 is done: A8 holds on the NVIDIA GPU of the Windows target machine. |
| 2026-12-10 | Changed | Tasks T85 to T95 drafted. The phase delivers six packages for Windows and Linux, with a done condition for them, as the owner decided. |
| 2026-12-10 | Created | Goal and done conditions from milestone M8 of the owner's handover. |
