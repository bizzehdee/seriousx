# T50: Backend traits and `GraphicsContext` in `core`

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Architecture](../docs/architecture.md#core-interfaces): the outline of `VideoDecoder`, `Renderer`, `DecoderBackend` and `RendererBackend`, and [Who owns the GPU device](../docs/architecture.md#who-owns-the-gpu-device).
- The owner's decision of 2026-12-10: `core` names `wgpu` types directly.

## Scope

In scope:

- `GraphicsContext`: the `wgpu` instance, adapter, device and queue that every backend shares.
- `VideoDecoder`, `Renderer`, `DecoderBackend` and `RendererBackend`.
- A helper for tests that builds a `GraphicsContext` on the `noop` backend of `wgpu`, behind the feature `test-support` of `core`. Justification: the tests of `core`, of `decoder-test-pattern` and later of `pipeline` and `renderer-wgpu` all need a context on a machine without a GPU, so the same code would exist in two places already in this phase.

Out of scope:

- The window's surface. T52 and T53 decide how the renderer gets it.
- Creating the context for a real GPU (T54). Selecting backends (T55).

## Design

`VideoDecoder::submit` takes the `EncodedVideoFrame` of the transport, not the bytes and a timestamp as in the architecture's outline. The decoded frame must carry the arrival time, and the frame's `contiguous` flag tells a decoder that data was lost. The outline allows changed signatures.

## Done when

- The types and traits exist in `core`, and `core` exports them.
- A test drives a list of decoder backends through the traits alone: a backend that cannot work reports its reason, and the next one gives a decoder that returns a frame.
- The checks pass on Windows and on Linux.

## Checks

The four commands of the workspace, on Windows and in WSL.
