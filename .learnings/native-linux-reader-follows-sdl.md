# The native Linux controller reader must number and resync as SDL does

Established: 2026-12-11, from the review of T149 and SDL's `SDL_sysjoystick.c` at `d9b6d25f` ([extract](../research/extracts/sdl-linux-joystick-evdev.md)); bugs B23 to B26.

- **Numbering.** SDL's controller database names a device's controls by SDL's numbering, so `Layout::of` in `crates/controllers-native/src/linux.rs` must keep it exactly: buttons from `BTN_JOYSTICK` to below `KEY_MAX`, then from code 0 (keyboard codes such as `KEY_RECORD` included); a hat only for a pair whose axes look digital; axes below `ABS_MAX` without a digital hat's. A change there shifts every index after it.
- **Dropped events.** On `SYN_DROPPED`, ignore events to the next `SYN_REPORT`, then read the whole state again (`EVIOCGKEY`, `EVIOCGABS`). Read it the same way when a device opens.
- **Bus.** On Linux the driver, and so the numbering, can differ between USB and Bluetooth for one device: take a database line only of the controller's own bus. Windows cannot tell the bus and looks on any bus.
- **X and Y on `xpad` pads the database lacks** are read by the kernel's positions, so they come out swapped (see [gilrs-driver-mapping-on-linux.md](gilrs-driver-mapping-on-linux.md)). The owner decided on 2026-12-11 that this stays: the button mapper of T120 is where a user sets them right.

Read when changing the native Linux reader or the database lookup.
