# T55: Backend selection in `pipeline`

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Features](../docs/features.md#backend-selection-and-manual-override). [Architecture](../docs/architecture.md#backend-selection-and-fallback): startup order steps 3 to 5, the candidate order and the manual override.

## Scope

In scope:

- The candidate lists in `pipeline`, each backend behind its own Cargo feature, all on by default:
  - decoders: `test-pattern` (feature `test-pattern`), which is taken only when an override names it. T57 puts `gpu-video` (feature `gpu-video`) before it;
  - renderers: `wgpu` (feature `renderer-wgpu`).
- `select(gfx, choice)`: probes the decoders, then the renderers, in candidate order, and returns the first decoder and the first renderer that work, with every `Unsupported` reason.
- `BackendChoice`: an optional decoder name, an optional renderer name, and the present mode for the renderer.
- An override takes only the named backend. A name that no backend has is refused with the list of names.
- The log: the selected pair and each `Unsupported` reason at `info`, which `--verbose` shows. When no decoder or no renderer works, `select` returns an error that holds every reason, so the user sees them without `--verbose`.
- Whether a pair can pass frames in GPU memory is the renderer's `accepts_gpu_frames`. T58 settles it; selection does not check it.

Out of scope:

- The command-line options (T56). The decoder backend of `gpu-video` (T57).
- Recovery (T61).

## Done when

- Tests, on the `noop` backend: without an override, the test pattern is not taken and the error says that no decoder works; with the override `test-pattern`, the test pattern is taken; an unknown decoder or renderer name is refused with the list of names; the renderer `wgpu` reports that a context without a window has no surface.
- The checks pass on Windows and on Linux, also with `--no-default-features` for `pipeline`.

## Checks

The four commands of the workspace, on Windows and in WSL, and `cargo clippy -p seriousx-pipeline --all-targets --no-default-features -- -D warnings`.
