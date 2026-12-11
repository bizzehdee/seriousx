# BUG-23: The native Linux reader ignores dropped events, so a release can be lost

## Source

[B23](../tasks/bugs.md); SDL's handling, [extract](../research/extracts/sdl-linux-joystick-evdev.md).

## Behaviour

- On `SYN_DROPPED`, the reader ignores every event of the device until the next `SYN_REPORT`. At that report it reads the device's whole state again (B24's reading of buttons, axes and hats) and gives the reading if it changed.
- The event handling moves out of `Device` into a part that holds no file, so that it can be tested without a device.

## Tests

- After `SYN_DROPPED`, a button event is ignored, and the next `SYN_REPORT` asks for the state to be read again.
- Without a drop, events apply as before.

## Done when

The checks pass. Not checked on a controller: an overflow cannot be brought about on demand.
