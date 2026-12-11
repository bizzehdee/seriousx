# T122: Decision record for an own controller layer in place of `gilrs`

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md), as the owner asked on 2026-12-10.
- Bug [B2](../tasks/bugs.md): the guide button does nothing on Windows; View and Menu together are the workaround.
- The owner's criteria, 2026-12-11, during this task: "the 2 core features are low latency, and maximum compatibility".

## Scope

- What the client needs from a controller layer, and what `gilrs` 0.11.2 (`gilrs-core` 0.6.8) gives and leaves out, read from its source in the `cargo` registry.
- Each path, with the guide button, the trigger motors, the delay it adds, the controllers it works with, the unsafe code it needs, and what it adds to the build and the packages:
  - Windows: Windows.Gaming.Input, XInput with its undocumented `XInputGetStateEx`, and GameInput.
  - Linux: evdev from the kernel's `xpad` and `hid-microsoft` drivers, and hidraw for the trigger motors.
  - SDL3, not in the task's list, because the owner's second criterion is compatibility.
- The cost of keeping `gilrs`, and the options for the owner.
- The record `docs/decisions/m9-controller-layer.md`, with the sources archived in `research/sources/t122-controllers-2026-12-11/` and indexed.

Out of scope: building any of it. The owner decides.

## Done when

- The record rates each path on the owner's two criteria and gives the options, with what stays unverified.
