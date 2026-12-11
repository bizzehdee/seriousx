# Phase 11: Own controller input (M10)

## Goal

Add a second controller input system of the client's own, built on each system's interfaces as the [controller layer record](../docs/decisions/m9-controller-layer.md) suggests, which the user can choose in place of `gilrs`. It brings the guide button on Windows, the trigger motors, and less delay on Windows, and keeps the controllers that `gilrs` supports through SDL's controller database read as data. `gilrs` stays the default, and stays in the build, until the owner is happy with the new system; removing it is a later decision of the owner's. This phase completes [Controller input system](../docs/features.md#controller-input-system).

The owner's criteria: low latency and maximum compatibility, with as few libraries as possible and no library swapped for a similar one.

## Tasks

- [ ] T145: Probes on the target machines, recorded in the controller layer record, before any backend is built. Needs the owner's controllers and presses. On Windows: whether `XInputGetStateEx` reads the guide button with the Game Bar's "Allow your controller to open Game Bar" on and off, whether Windows.Gaming.Input's `RawGameController` shows the guide button, and the cost of polling every 1 ms. On Linux: the evdev devices and events of the owner's controllers, and whether the trigger motors answer a hidraw report over Bluetooth.
- [x] T146: The choice of input system: a backend interface in the `input` crate over controller reading and rumble, with `gilrs` behind it unchanged and the default; a setting in the settings window, `seriousx.toml` and the command line that picks the own system, with names that the owner chooses. Its unsafe code goes in a backend crate, as the dependency rules require. [Summary](../summaries/summary-TASK-146.md)
- [x] T147: SDL's controller database as data: the file bundled with the client, with its licence in `NOTICE`; an own parser and the mapping of a controller's buttons and axes by its vendor, product and version, with tests. [Summary](../summaries/summary-TASK-147.md)
- [x] T148: The Windows backend: Windows.Gaming.Input, `Gamepad` for Xbox controllers and `RawGameController` mapped by T147's database for others, polled every 1 ms; connection and disconnection; names; rumble with all four motors; the guide button through `XInputGetStateEx` if T145 confirms it. [Summary](../summaries/summary-TASK-148.md)
- [ ] T149: The Linux backend: the evdev devices under `/dev/input`, found by scanning and watched with `inotify`, read with `epoll`; the guide button (`BTN_MODE`); rumble through `FF_RUMBLE`; T147's database for controllers the kernel does not lay out as an Xbox controller.
- [ ] T150: The trigger motors over Bluetooth on Linux, through hidraw, if T145 confirms them; the udev rule that lets the user open the device, in the deb and the rpm, and what the Flatpak can and cannot do.
- [ ] T151: The delay from a controller's change to the input packet sent, with each input system, on both target machines, recorded in `docs/decisions/`.
- [ ] T152: Acceptance: the owner plays with the own system on Windows and Linux, with an Xbox controller and another one. The owner then decides whether it becomes the default, and later whether `gilrs` leaves.

## Done when

- The own input system can be chosen on Windows and Linux, and gives every button, stick and trigger, the guide button, and rumble on the controllers the probes cover.
- Its delay is measured against `gilrs` on both target machines.
- The owner has played with it, and has decided on the default.

## Open questions

- The names of the setting and its options (T146): the owner's to give.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-11 | Changed | T148 is done: the owner played with the native input on Windows; the trigger motors are left to T152. |
| 2026-12-11 | Changed | T146 and T147 are done; T148 and T149 are built and wait for the owner's runs; T145's Windows half is recorded. |
| 2026-12-11 | Created | T145 to T152: an own controller input system beside `gilrs`, chosen by a setting, as the owner asked after T122. |
