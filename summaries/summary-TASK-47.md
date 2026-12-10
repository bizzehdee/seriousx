# T47 summary: decision record for `gpu-video`, `wgpu`, `winit` and `egui`

Spec: [spec-TASK-47](../specs/spec-TASK-47.md). Finished on 2026-12-10.

## What was done

- [Desk check of the decode and render crates](../docs/decisions/m4-decode-render-desk-check.md): versions, licences, maintenance state, the versions that work together, the size of the dependency tree, advisories, how the device is created and the adapter selected, and the frame delay.
- The advisory queries are archived as `research/sources/osv-m4-render-tree-2026-12-10.json` and indexed.
- [Risks](../docs/risks.md): A7 states the result. [Stack](../docs/stack.md): the versions, and the corrected note on device creation.

## Result

- The set that works together is `gpu-video` 0.5.0, `wgpu` 30.0.2, `winit` 0.30.13 and `egui` 0.38.0. `wgpu` 31 and the `winit` 0.31 beta do not fit.
- A7 holds at the desk for the recorded stream: the frame sorter holds nothing, because the console's stream says that no frame is reordered. The parser would hold each picture until the next one arrives; the decoder backend must signal the end of each picture.
- Since 0.5.0 the application selects the adapter itself, so the GPU without `VK_KHR_video_maintenance1` on the Windows development machine is passed over.
- One advisory notice, for an unmaintained font parser that `winit` brings in by default on Linux. A feature choice removes it.

## Checks

A record has no test. `cargo check` of a crate that depends on the three crates passed on Windows and in WSL, in a copy of the workspace outside the repository. The workspace itself is unchanged, so its tests were not run again.

## Deviations from the spec

- The reading of the source and the measurements began before the spec was written. The spec was written before the record.
- The task names three crates. The record also covers the three `egui` crates, because their requirements decide the `wgpu` and `winit` versions.

## Not verified

- Any decode on a GPU, the measured delay, and whether a driver accepts level 5.1: T57 and T63.
- Linking a binary with these crates on Linux. Only `cargo check` ran.
- Whether the owner's GPUs show the decoder fault that was fixed after release 0.5.0.

## Open

No dependency is added. The owner approves the lines in the record first.
