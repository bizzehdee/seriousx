# gilrs without an SDL mapping on Linux: trigger axes, no starting value, X and Y swapped

Established: 2026-12-10, from probes of the owner's "Generic X-Box pad" (Linux `xpad` driver) with `gilrs` 0.11.2, and from the source of `gilrs` and `gilrs-core` 0.6.8 (bugs B7 and B8).

**Since 2026-12-12** `gilrs` is no longer in the build ([#193](https://github.com/bizzehdee/seriousx/issues/193)). What it says about `gilrs` is history; what it says about the `xpad` driver's codes still holds, and [native-linux-reader-follows-sdl.md](native-linux-reader-follows-sdl.md) relies on it.

When `gilrs` has no SDL mapping for a pad, `mapping_source()` is `MappingSource::Driver`, and its own evdev mapping applies:

- The triggers, which `xpad` reports on `ABS_Z` and `ABS_RZ`, are the axes `Axis::LeftZ` and `Axis::RightZ`. The pad has no `Button::LeftTrigger2` or `RightTrigger2`. An axis's raw range is mapped to -1 to 1, so a released trigger is about -1 (-0.992 for 0 to 255) and a full one 1.
- An axis has no value until its first event, and `Gamepad::value` reads 0.0 for it. `gilrs-core` compares the device's state with values that start at 0, so a trigger at rest (raw 0) sends no event. Use `axis_data`, which is `None` until then.
- `xpad` reports the X button as `BTN_X`, which Linux defines as `BTN_NORTH` (0x133), and Y as `BTN_Y`, which is `BTN_WEST` (0x134). `gilrs` names the codes by position, so X arrives as `Button::North` and Y as `Button::West`: swapped against the client's mapping. The PlayStation drivers report the left face button as `BTN_WEST` by position, so no swap suits every driver.

`gilrs::Gilrs::new` reads SDL mappings from the `SDL_GAMECONTROLLERCONFIG` environment variable, so a user can give such a pad an SDL mapping without a change to the client. The owner chose not to work around such pads in the client (B8): the button remapping of T120 is the way to set them right.

To see how `gilrs` maps a pad, build a small probe in a git-ignored `target/` folder that prints `mapping_source()`, `button_code` and `axis_code`, and the events while the owner presses the buttons.
- The swap is fixed per controller by the remapping of T120 (2026-12-11): `[buttons."Generic X-Box pad"]` with `x = "y"` and `y = "x"`. Remapping names a controller button by what it sends by default, so on this pad the physical X is "y".
