# A new NVIDIA Vulkan device finishes its first work late

Established: 2026-12-14, diagnosing [#200](https://github.com/bizzehdee/seriousx/issues/200) on the Windows machine with a probe test (not kept).

- On the NVIDIA RTX PRO 500 under Vulkan, work submitted just after `request_device` finished 16 to 71 ms after submit. Everything submitted in that time finished together, so with frames every 16 ms the first four took about 64, 47, 30 and 13 ms.
- With 500 ms between making the device and the first submission, the first submission finished in under 1 ms. The cause is the time since the device was made, not the first submission's own work.
- The same GPU under DirectX 12, and the Intel Arc Pro 140T under either backend, finished the first submission in under 2 ms.
- `wgpu`'s `poll` was called thousands of times in that time without the callback running, so the driver had not signalled the work done.
- So a test that times GPU work on a new device submits one piece of work and waits for it first. The client meets this only at start, before a session's frames.
- Not established: what the driver does in that time, and whether Linux's NVIDIA driver does the same.
