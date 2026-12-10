# Phase 1: Foundation (M0)

## Goal

Create the workspace and all crates as empty shells, as laid out in [Architecture](../docs/architecture.md#workspace-layout). Add automated builds for Linux and Windows that run build, test, `clippy` and `rustfmt`. Record the `vulkaninfo` result for each target machine. This phase delivers no feature in [Features](../docs/features.md).

## Tasks

- [x] T1: Cargo workspace with eleven empty crate shells. [Spec](../specs/spec-TASK-1.md) [Summary](../summaries/summary-TASK-1.md)
- [ ] T2: Automated build on Linux and Windows that runs build, test, `clippy` and `rustfmt`, started by hand only. [Spec](../specs/spec-TASK-2.md) The spec's push and pull-request triggers were replaced by a manual trigger on the owner's instruction of 2026-12-10; the summary must record this deviation.
- [x] T3: Record of the Vulkan Video extensions on the Windows target machine. [Spec](../specs/spec-TASK-3.md) [Summary](../summaries/summary-TASK-3.md)
- [x] T4: Record of the Vulkan Video extensions on the Linux target machine. The owner must run `vulkaninfo` on that machine. [Spec](../specs/spec-TASK-4.md) [Summary](../summaries/summary-TASK-4.md)

## Done when

- One run of the automated build, started by hand, passes on Linux and on Windows.
- For each target machine, the four required Vulkan extensions are confirmed or a gap is recorded in `docs/decisions/`.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Created | Goal and done conditions from milestone M0 of the owner's handover, with tasks T1 to T4. |
