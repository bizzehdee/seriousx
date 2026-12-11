# T85: Decision record for assumption A8

## Source

- Phase document: [Phase 9](../tasks/task_phase_9.md).
- Feature served: [Video stream](../docs/features.md#video-stream). The record answers assumption A8 in [Risks](../docs/risks.md): "`gpu-video` works on the Windows target with the installed GPU driver."

## Scope

In scope:

- The GPU drivers installed on the Windows target machine today, read with `vulkaninfo --summary`, compared with the drivers of the M0 record and of the Windows runs in M4.
- One run on Windows of the three ignored tests that need a GPU: `cargo test -p seriousx-pipeline -p seriousx-renderer-wgpu -p seriousx-decoder-gpu-video --locked -- --ignored`. The recorded-stream test runs only if a recording is at hand; the agent does not make one, as that needs the console.
- One run of `seriousx play --decoder=test-pattern --verbose` under `timeout`, for the log of the GPU that `create_graphics` selects.
- The evidence already recorded on this machine: the decoded recordings of T57 and the owner's live run of T59.
- A new record `docs/decisions/a8-gpu-video-on-windows.md`, and the A8 row of `docs/risks.md` with its revision row.

Out of scope:

- Any change to code.
- A live session or a new recording, which need the console (T87).
- Windows machines other than the target machine.

## Units of work

1. **Record.** Run the driver read, the ignored tests and the test-pattern run. Write the record with the date, the GPUs and drivers, each result as observed, the earlier evidence with its source, and what stays unverified. Update the A8 row of `docs/risks.md`. Done when the record states whether A8 holds and on which evidence.

## Done when

- `docs/decisions/a8-gpu-video-on-windows.md` states whether A8 holds on the Windows target machine, with each result labelled as observed today or taken from an earlier task.
- `docs/risks.md` gives the result in the A8 row.
- The workspace checks pass.
