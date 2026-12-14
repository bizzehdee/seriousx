# WGSL arrays indexed at run time are slow on the NVIDIA GPU

Established: 2026-12-14, measuring NIS for #199 on the Windows machine with `crates/renderer-wgpu/tests/scaling_cost.rs` (Vulkan).

- NIS's first port filled and read local arrays in loops whose indices were loop variables (`taps_y[i]`, `(*p)[i][j]`). On the NVIDIA RTX PRO 500 it took 2.25 ms at 1920x1080 to 2560x1440. On the Intel Arc Pro 140T it took 0.89 ms.
- Writing the same sums with constant indices (a `dot` of six named elements, then the six results) took 0.51 ms on the NVIDIA GPU, with images matching to one level. The Intel GPU stayed at 0.89 ms.
- The cause was found by removing one part of the shader at a time: the coefficient loads, the branches and the diagonal filters cost little; the 6x6 base filter's loops cost almost all of it.
- Not established: whether naga's SPIR-V or NVIDIA's compiler keeps those arrays in memory, and whether DirectX 12 behaves the same.
- So in a fragment shader that runs per pixel, index arrays by constants, and measure on the NVIDIA GPU as well as the Intel one before trusting a time.
