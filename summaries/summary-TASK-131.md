# T131: Software renderer backend

## Spec

[spec-TASK-131](../specs/spec-TASK-131.md)

## Work carried out

1. **Backend.** `SoftwareRendererBackend` (`software`) in `crates/renderer-wgpu/src/backend.rs`: the `wgpu` renderer, refused unless the adapter's device type is `Cpu`. It is in the candidate list after `wgpu`, taken only when named.
2. **GPU context.** `create_graphics` takes `software`: then it skips the video device and asks for `wgpu`'s fallback adapter, and logs `software=true`. `is_software_renderer` tells `play.rs` whether the renderer named asks for it.
3. **Choice.** `renderer_choices` lists every renderer for the settings window, which now offers `software`; the settings window refuses `software` with `gpu-video` with the reason. `--renderer software` works as any renderer name.
4. **Tests.** The adapter check (only `Cpu` is a software adapter); on the test device, which reports itself a CPU adapter, only the missing window is refused; the choices list and the software check; the settings refusal; and an ignored test that sets up the software context, run on Windows.
5. **Documents.** The Backend selection section of `docs/features.md`.

## Deviations from the spec

- The spec named a test of the refusal on the test device; that device reports a CPU adapter, so the refusal is tested on the device type alone, and the backend on the test device is checked to pass the adapter check.
- The ignored test sets up the software context but draws no picture; the drawing was checked with the test pattern below.

## Verification

- On Windows: the ignored test passes on Microsoft Basic Render Driver. `seriousx play --decoder=test-pattern --renderer=software --verbose` ran for 8 seconds under `timeout` and logged "GPU selected adapter=Microsoft Basic Render Driver video_decode=false software=true" and "decoder and renderer selected decoder=\"test-pattern\" renderer=\"software\"", with no warning or error.
- The checks: on Windows 609 tests passed (build and tests in a second target folder, as the owner's client held the first), in WSL 637; none failed; `cargo fmt` and `cargo clippy` with warnings as errors pass on both.

## Not verified

- The pattern on the screen, and its frame rate, in software: the owner's check.
- llvmpipe through `wgpu` on the Linux target machine.

## Follow-up

- T128 and T129: a software decoder, which forced software rendering needs for a live stream.
