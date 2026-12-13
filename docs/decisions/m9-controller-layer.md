# M9: An own controller layer in place of `gilrs`

**Later:** the owner decided on 2026-12-12 to remove `gilrs`, and the client's own controller input became the only one ([#193](https://github.com/bizzehdee/seriousx/issues/193)).

Researched on 2026-12-11 by the code agent, for T122 in [Phase 10](https://github.com/bizzehdee/seriousx/milestone/10), as the owner asked on 2026-12-10. The owner decides whether to build anything. The owner's criteria, given during the work: "the 2 core features are low latency, and maximum compatibility".

Sources: `gilrs` 0.11.2 and `gilrs-core` 0.6.8 read from the `cargo` registry (a crates.io release cannot change); SDL's XInput loader and gamepad header (`libsdl-org/SDL` at commit `d9b6d25f`) and the Linux `xpad` and `hid-microsoft` drivers (`torvalds/linux` at commit `b3b75d4f`), read in their repositories; the rest archived in `research/sources/t122-controllers-2026-12-11/` (Microsoft Learn excerpts, the GameInput redistributable's licence, SDL's licence, and the `xpad` and `hidraw` documents).

## What the client needs

- Every button, both sticks and both triggers of the followed controller, as soon as they change, on Windows and Linux, from Xbox controllers first and from other controllers too; connection and disconnection; the controller's name, for the setting and the button maps.
- The guide button, which the console needs for its guide (B2).
- The console's rumble, which has four motors: the two in the body and one in each trigger (`crates/input/src/rumble.rs`).

## What `gilrs` gives, and what it leaves out

- **Controllers.** It covers every controller the system reports, and maps non-Xbox ones with SDL's controller database, which it bundles: 859 Windows entries and 717 Linux entries in `gilrs` 0.11.2. That breadth is what an own layer would have to match.
- **The guide button.** On Linux it maps the kernel's `BTN_MODE`. On Windows it never gives it: its Windows.Gaming.Input backend reads the `GamepadButtons` table, which has no guide button, and its XInput backend maps none (B2).
- **The trigger motors.** Its Windows backend sets `LeftTrigger` and `RightTrigger` of `GamepadVibration` to 0 (`gilrs-core` `src/platform/windows_wgi/ff.rs`), and on Linux it has only the kernel's `FF_RUMBLE`, of two motors. The client folds the console's trigger motors into the body's weak motor (`Rumble::dual_motors`).
- **Delay.** On Windows its event thread reads every controller, then sleeps 8 ms (`EVENT_THREAD_SLEEP_TIME`, `src/platform/windows_wgi/gamepad.rs`): a change waits up to 8 ms, about 4 ms on average, before the client sees it. On Linux it waits on the kernel's events with `epoll`, so it adds no wait. The client waits on `gilrs`'s events without polling of its own.
- **Unsafe code.** None in its Windows backend (the `windows` crate's WinRT calls are safe); 56 uses in its Linux backend, for `ioctl` and `udev`. None in the client.

## Each path

### Windows

| Path | Guide button | Trigger motors | Delay | Controllers | Unsafe code | Build and packages |
|---|---|---|---|---|---|---|
| **Windows.Gaming.Input** (`windows` crate, feature `Gaming_Input`) | No: not in `GamepadButtons` | Yes: `GamepadVibration.LeftTrigger` and `RightTrigger`, on Xbox One controllers and later | Readings are polled; a 1 ms poll adds at most 1 ms | Xbox controllers as `Gamepad`; others as `RawGameController`, with no mapping unless the client brings SDL's database | None | `windows` 0.62.2 is already in the lock file through `gilrs`; a direct dependency needs the owner's approval |
| **XInput**, with `XInputGetStateEx` (ordinal 100 of `xinput1_4.dll`) | Yes: bit `0x0400`, from an undocumented call that SDL uses ("for the guide button, we think") | No: `XINPUT_VIBRATION` has two motors | Polled; cheap enough for 1 ms | Xbox-compatible controllers only, at most 4 | Small: a function looked up by ordinal and called through a pointer | `xinput1_4.dll` is part of Windows |
| **GameInput** | Yes: `GetSystemButtonState` (v4), or the guide callback of v0 | Yes: "access to the impulse trigger" | A reading callback, so no polling | The widest of the three on Windows; Microsoft updates its device support in the redistributable | Large: GameInput is "C++ interfaces instead of flat C functions"; neither the `windows` crate nor crates.io has bindings, so the client would declare the interfaces' tables itself | v1 and later need Microsoft's redistributable, whose terms require that "distributors and external end users … agree to terms that protect it and Microsoft" and an indemnity: unsuitable for an open-source package. v0 is part of Windows 10 19H1 and later (this laptop has 0.2309), "static", and recommended with the redistributable |

Whatever the path, **Windows may take the guide button**: with the setting "Allow your controller to open Game Bar" (`UseNexusForGameBarEnabled`) on, a press opens the Game Bar. Microsoft's own convention is View and Menu together "to send a Guide button to the focused application", which the client already does (B2).

### Linux

| Path | Guide button | Trigger motors | Delay | Controllers | Unsafe code | Build and packages |
|---|---|---|---|---|---|---|
| **evdev** (the kernel's `xpad` for USB, `hid-microsoft` for Bluetooth) | Yes: `BTN_MODE` (as `gilrs` gives it) | No: both drivers send 0 for them (`xpad` "left trigger"/"right trigger" bytes; `hid-microsoft` sets only the strong and weak magnitudes) | Events, no polling | Every controller the kernel knows, with SDL's database for non-Xbox mappings | Some: the input `ioctl`s, as `gilrs` has | None new |
| **hidraw**, for the trigger motors over Bluetooth | — | Yes over Bluetooth: `hid-microsoft`'s rumble report 3 has room for the trigger magnitudes; the client writes the report itself | — | Xbox controllers over Bluetooth only; not over USB, where `xpad` owns the device and it is not HID, so trigger rumble there needs a kernel change | None: a report written to a device file | hidraw nodes are made by udev rules, and are not open to the user without one: a udev rule in each package |

### SDL3, across both

Not in the task's list, but the reference for compatibility: SDL (zlib licence) has the guide button (`SDL_GAMEPAD_BUTTON_GUIDE`, read on Windows through XInput's ordinal 100 among others), the trigger motors (`SDL_RumbleGamepadTriggers`), and the controller database that `gilrs` bundles. Rust reaches it through `sdl3` 0.23.0 (MIT) and `sdl3-sys` 0.7.4 (SDL 3.4.22, zlib). It is a C library: it must be built with the client, or shipped, or taken from the system (the freedesktop runtime has it). Its delay was not measured.

## The cost of keeping `gilrs`

No code. The three gaps stay: no guide button on Windows (View and Menu instead), no trigger motors anywhere, and up to 8 ms more delay on Windows.

## The options

| Option | Delay | Compatibility | What it costs |
|---|---|---|---|
| **A. Keep `gilrs`** | Up to 8 ms on Windows | Widest, through SDL's database | Nothing |
| **B. Keep `gilrs`, and add the Xbox extras beside it**: on Windows, read Xbox controllers through Windows.Gaming.Input every 1 ms, with their trigger motors, and the guide button through `XInputGetStateEx`; on Linux, the trigger motors over Bluetooth through hidraw; every other controller through `gilrs` as now | At most 1 ms for Xbox controllers on Windows; others as now | As now | A direct `windows` dependency (approval), a little unsafe code for the ordinal, a udev rule in the Linux packages, and two ways of reading a controller on Windows to keep in step |
| **C. An own layer in place of `gilrs`**: Windows.Gaming.Input with XInput's guide button on Windows, evdev with hidraw on Linux | At most 1 ms on Windows | Narrower, unless the client also parses SDL's database for non-Xbox controllers | The most code to write and keep: device discovery, hot-plug, two systems' input and rumble, the mapping database |
| **D. SDL3 in place of `gilrs`** | Not measured | Widest, and SDL keeps it current | A C library in the build or the packages; its own event loop beside `winit`'s |

Weighed on the owner's two criteria: A keeps compatibility and leaves the Windows delay; B keeps compatibility and removes the Windows delay for Xbox controllers, with the guide button and trigger motors, but keeps `gilrs` and adds a second way of reading controllers; C serves both criteria only if it also brings SDL's controller database; D swaps one library for another.

## The owner's direction

On 2026-12-11, after reading the options: "id rather minimise libraries too, the point of writing our own is to use OS api's. theres no real point in removing 1 library to replace it with a different but similar library". So D is ruled out, and B keeps the library the layer is meant to remove.

That leaves **C, on the systems' own interfaces**, which the agent now suggests:

- **Windows:** Windows.Gaming.Input for every controller, polled every 1 ms (`Gamepad` for Xbox controllers, with the trigger motors; `RawGameController` for others, mapped by the database below), and `XInputGetStateEx` for the guide button. Through the `windows` crate, Microsoft's own bindings to these interfaces, already in the lock file through `gilrs`.
- **Linux:** the kernel's evdev devices read with `epoll`, found by scanning `/dev/input` and watching it with `inotify`, as `gilrs` does without udev, and rumble through the kernel's `FF_RUMBLE`; hidraw for the trigger motors over Bluetooth, with a udev rule in the packages. Through `libc`, already in the lock file. This is where the unsafe code is: the `ioctl`s, `epoll` and `inotify`, in the input crate, which would become a backend crate for it.
- **Compatibility:** SDL's controller database as a data file (zlib-style licence, an entry in `NOTICE`), parsed by the client, so that non-Xbox controllers keep the mappings they have today. A data file is not a library.
- **What leaves:** `gilrs`, with the 8 packages that leave the lock file with it alone, by T106's count ([crate review](t106-crate-review.md)).
- **The cost:** the largest of the options: discovery and hot-plug on both systems, two systems' input and rumble, the database's parser, and tests for each. It would be its own phase of tasks.

The owner decides whether to build it.

## The owner's decision

On 2026-12-11 the owner chose to build C as a second input system that the user can choose, and to keep `gilrs` as the default until the owner is happy with the new one: [Phase 11](https://github.com/bizzehdee/seriousx/milestone/11), T145 to T152.

## Not verified

- That `XInputGetStateEx` reads the guide button on this laptop, with the Game Bar setting on and off: it needs the owner's controller and presses.
- Whether Windows.Gaming.Input's `RawGameController` shows the guide button among its buttons.
- The delays above are read from the code. On Linux they were measured later, for both systems, in the [delay record](m10-controller-delay.md); on Windows they were not, because T151 was dropped.
- GameInput v0's guide callback, and how the Game Bar setting affects it.
- SDL3's delay and its fit with `winit`.
- The Xbox Wireless Adapter on Linux, which needs a driver outside the kernel; not researched.

## T145: probes on the target machines

### Windows, 2026-12-11

A throwaway probe on the Windows target machine read the owner's controller, a PDP "Xbox One Game Controller" (vendor `0e6f`, product `02ed`) on a USB cable, every 1 ms for 60 seconds while the owner pressed its buttons, then 30 seconds more with the Game Bar setting off.

- **`XInputGetStateEx` reads the guide button**: bit `0x0400`, 9 presses of 9 with "Allow your controller to open Game Bar" on, and 6 of 6 with it off. With the setting on, the Game Bar opened as well: Windows takes the press, and the client sees it too. Every other button arrived with its usual bit.
- **Its cost**: 14.7 and 14.0 µs per read of the slot in use, about 1.5 % of one processor core at a read every 1 ms. A read of an empty slot costs far more (the first run, which also read the three empty slots, averaged 184 µs), so only slots in use should be read every 1 ms.
- **Windows.Gaming.Input** listed the controller as a `RawGameController` of 14 buttons, 6 axes and no switches, after 0.2 to 0.3 seconds, and each read took 0.4 µs, but no reading ever changed. The candidate, not tested: the probe was a console program with no window, and Windows.Gaming.Input gives a desktop program's readings only while one of its windows has focus. T148 tests it in the client's window.
- **T148 answered it**, 2026-12-11: in a live session with `--input-system native`, inside the client's window, Windows.Gaming.Input read every button, both sticks and both triggers of the same controller, the guide button arrived through XInput and opened the console's guide, and the body's motors rumbled. So the probe got no readings because it had no window.

### Linux, 2026-12-11

Throwaway probes on the Linux target machine (Ubuntu, kernel 7.0, GNOME on Wayland) read the owner's controller, the same PDP pad on a USB cable, through SeriousX's native reader and with raw kernel calls outside it.

- **The device.** One evdev device, "Generic X-Box pad", bus USB, vendor `0e6f`, product `02ed`, version `6407`, on the kernel's `xpad` driver; its USB interface is class `ff`, subclass `47`, protocol `d0`, the Xbox One family's. Keys: the 11 of `BTN_SOUTH`, `BTN_EAST`, `BTN_NORTH`, `BTN_WEST`, `BTN_TL`, `BTN_TR`, `BTN_SELECT`, `BTN_START`, `BTN_MODE`, `BTN_THUMBL` and `BTN_THUMBR`; no trigger or d-pad buttons. Axes: the sticks `ABS_X`, `ABS_Y`, `ABS_RX`, `ABS_RY` from -32768 to 32767 with fuzz 16 and flat 128; the triggers `ABS_Z` and `ABS_RZ` from 0 to 1023; the d-pad as `ABS_HAT0X` and `ABS_HAT0Y` from -1 to 1, a digital hat. Force feedback: `FF_RUMBLE`, `FF_PERIODIC` with its waveforms, and `FF_GAIN`. The keyboard's interface that udev tags as a joystick ([learning](../../.learnings/udev-tags-keyboard-interfaces-as-joysticks.md)) has no `BTN_SOUTH`, and the native reader left it out.
- **The events.** Through the native reader, every button, the guide button (`BTN_MODE`), the d-pad, both triggers from 0 to 1 and both sticks to their full range arrived as the owner pressed them, each as one reading. Asked to press X then Y, the reader gave Y then X, which matches `xpad`'s swap for a pad without a database line ([learning](../../.learnings/native-linux-reader-follows-sdl.md)); the order the owner pressed in is not confirmed.
- **Rumble.** No rumble at full strength, from the native reader, a raw `FF_RUMBLE` call, `gilrs`, Chrome or Steam. A `usbmon` capture showed `xpad` sending 127 for full strength, and the pad drops a rumble above 100: [#192](https://github.com/bizzehdee/seriousx/issues/192), fixed by scaling into 100 for these pads ([learning](../../.learnings/xpad-xbox-one-rumble-limit.md)). After the fix, the native reader's full-strength rumble moved both body motors in full.
- **The state at connect.** The pad reports no button held through its connection, and no release after it ([learning](../../.learnings/xpad-reports-no-held-buttons-at-connect.md)), so B24's read at open shows nothing with this pad.
- **The trigger motors over Bluetooth.** Not run on 2026-12-11: the owner's pad is wired, and on USB `xpad` drives it as a USB device with no hidraw node. Run on 2026-12-12 with a Bluetooth pad: see below.

### Linux, Bluetooth, 2026-12-12 (T150)

The owner's "Xbox Wireless Controller" (vendor `045e`, product `0b13`, the Series X|S controller) on Bluetooth, on the same machine. The kernel binds it to `hid-microsoft`, which gives it an evdev device and a hidraw node. Without a udev rule the hidraw node is root's only (mode `0600`), while the evdev device carries the seat's ACL; the probe ran after the owner gave their user access with `setfacl`.

The report, from `hid-microsoft.c` (kernel commit `b3b75d4f`, `ms_ff_worker`) and SDL's `SDL_hidapi_xboxone.c` (commit `d9b6d25f`, `HIDAPI_DriverXboxOne_UpdateRumble`), which agree: output report 3, nine bytes, `03 <enable> <left trigger> <right trigger> <left body> <right body> <duration in 10 ms> <start delay> <loop count>`, each strength 0 to 100. SDL sends enable `0F`, duration `FF`, delay `00`, loop count `EB`. The kernel sends enable `03` (its `ENABLE_WEAK` and `ENABLE_STRONG`), the trigger strengths always 0, and duration and loop count `FF`.

A throwaway probe wrote the report to the hidraw node, a step at a time for two seconds at strength 60, and the owner reported what they felt:

| Step | Report | Felt |
|---|---|---|
| 1 to 4 | Each motor alone (left trigger, right trigger, left body, right body), enable `0F` | Rumble at each step |
| 5 | All four, enable `0F` | Rumble |
| 6 | Both triggers, enable `03` (the kernel's mask) | Nothing |
| 7 | Both body motors through the kernel's `FF_RUMBLE` on the evdev device | Rumble |
| 8 | Both triggers through hidraw, then the kernel's body rumble one second later | Rumble |

So the trigger motors answer report 3 over hidraw, and only when enable bits 2 and 3 are set. The kernel's force feedback never sets them and always sends 0 for the triggers, so it cannot move the trigger motors: T150's condition holds.

Not determined: whether, in step 8, the triggers went on once the kernel's report arrived, or stopped. The owner reported rumble in that step and not which motors. A client that sends all four strengths in one report through hidraw, and none through the kernel while it has the node open, does not depend on it.

