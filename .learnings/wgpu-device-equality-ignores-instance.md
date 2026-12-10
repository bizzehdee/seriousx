# `wgpu` tells devices apart only within one instance

Established: 2026-12-10, with `wgpu` 30.0.2 (T58).

`wgpu::Device` implements `PartialEq`, and the comparison uses only the device's index (`impl_eq_ord_hash_proxy!(CoreDevice => .id)` in `src/backend/wgpu_core.rs`). Each `wgpu::Instance` counts its indices on its own.

Observed: two devices of the `noop` backend, each from its own instance, compared equal. Two devices requested from the same adapter of one instance compared unequal.

So:

- A check that a texture belongs to "the same device" is sound only when every device comes from one instance. SeriousX has one instance, in `GraphicsContext`.
- A test of such a check must make the second device from the same instance.
