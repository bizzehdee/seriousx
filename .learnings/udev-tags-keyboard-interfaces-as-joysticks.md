# udev can tag a keyboard's interface as a joystick, and gilrs lists it as a gamepad

Established: 2026-12-10, on Ubuntu 26.04.1 with a Keychron K10 keyboard and a PDP Wired Controller for Xbox Series X, both on USB (bug B3).

**Since 2026-12-12** `gilrs` is no longer in the build ([#193](https://github.com/bizzehdee/seriousx/issues/193)). The udev fact still holds: the native Linux reader follows only a device with the A button (`BTN_SOUTH`), which the keyboard's interface lacks.

- udev gave the keyboard's "System Control" interface a `/dev/input/by-id/*-if02-event-joystick` link, and the user can read it, as with a real gamepad.
- `gilrs` 0.11.2 listed that interface as gamepad 0, with a driver mapping, and the controller as gamepad 1. A probe printed the list.
- The keyboard interface had no South button, no Start button and no stick axes; the controller had all three. Those controls tell the two apart.
- So on Linux the first gamepad `gilrs` lists need not be a gamepad. Code that chooses a device (T109, and an own controller layer, T122) must not take the first one.
