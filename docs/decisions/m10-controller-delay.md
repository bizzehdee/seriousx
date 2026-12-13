# M10: Controller delay with each input system

**Later:** the owner dropped T151 on 2026-12-13: with `gilrs` removed ([#193](https://github.com/bizzehdee/seriousx/issues/193)) there is no second system to compare, and the owner had played with the native system for hours without a problem. The Windows target machine was not measured, and the Linux runs stay below the 100 delays the task asked for.

Phase 11's Done when asks for the delay of the native input system measured against `gilrs` ("Compatible") on both target machines (T151). The [controller layer record](m9-controller-layer.md) gave those delays as read from the code. This file gives them measured, and the method, so that a later run measures the same way.

## What is measured

`seriousx play --measure-input-delay`, a hidden option, measures the time from a press of the A button to the hand-over of the input packet in which A goes down to the transport.

- **Start.** A watcher of its own (`crates/controllers-native/src/press_watch.rs`), the same for both input systems:
  - On Linux it reads, read-only and without grabbing them, the evdev devices that have the A button (`BTN_SOUTH`), so no keyboard, and follows a controller that connects again. Each press is the kernel's timestamp of the event, on `CLOCK_MONOTONIC` (`EVIOCSCLOCKID`), the clock of Rust's `Instant`.
  - On Windows it polls Windows.Gaming.Input's gamepads every 1 ms, and a press is the time of the poll that first sees A held, so the start can be up to about 1 ms late. The reading's own `Timestamp` is not used: its unit and epoch are not documented.
- **End.** The time `GamepadLink::flush` (`crates/app/src/gamepad_link.rs`) gets back from the transport's send of the packet.
- **Pairing**, when the session ends: each packet in which A goes down takes the nearest unpaired press from 100 ms before it to 2 ms after it. The 2 ms allows for the Windows watcher's late start; such a delay is kept, below zero. Presses and packets left unpaired are counted.
- **Figures**: the minimum, the median, the 95th percentile and the maximum, each percentile by nearest rank, in milliseconds to two decimals.

It does not measure the controller, its radio or cable, or the system's driver before the event, nor the network and the console after the hand-over. So the figures are each input system's own share of the delay, not the delay a player feels.

**How to run it.** `seriousx play --measure-input-delay`, with the controller to measure, its A button sending A. Once connected, press A about 100 times, about twice a second, on a screen of the console where A does nothing harmful, then close the window. The client writes the figures when the session ends. The runs below chose the system with `--input-system compatible` or `native`; that option went with `gilrs` (#193).

## Linux target machine

Measured on 2026-12-12 in T151.

- Machine: AMD Ryzen 9 5950X, Ubuntu 26.04.1, kernel 7.0.0-48-generic.
- Controller: PDP Wired Controller for Xbox Series X (`0e6f:02ed`), on USB, driver `xpad`.

| System | Delays | Minimum | Median | 95th percentile | Maximum | Presses unpaired | Packets unpaired |
|---|---|---|---|---|---|---|---|
| Compatible | 51 | 0.03 ms | 0.04 ms | 0.05 ms | 0.05 ms | 2 | 2 |
| Native | 52 | 0.04 ms | 0.06 ms | 0.08 ms | 0.35 ms | 1 | 1 |

The Compatible run has 51 delays and the Native run 52, below the 100 the task asked for; the owner decided on 2026-12-12 to keep both. Why a few presses and packets were left unpaired in each is not known.

On Linux both systems hand A's packet over within a tenth of a millisecond of the kernel's event: `gilrs` waits on the devices with `epoll` and reads an event as it comes, as the native reader does with `poll`. The native median is 0.02 ms higher. The code suggests why, not measured: the native reader's own thread passes each reading to the gamepad thread through a channel, one hand-over more than `gilrs`, which reads on the gamepad thread itself.

Earlier runs with the owner's Xbox Wireless Controller on Bluetooth are not counted. The controller connected again three times during them, each time as a new device, and the watcher of the time opened the devices only at the start, so it lost most presses (about 9 of 50 in one run) while `gilrs` followed the new device. The watcher now follows a controller that connects again; that is not yet checked with a controller.

## Windows target machine

Not measured: T151 was dropped first.

## Result

On Linux, the native system hands A's packet to the transport within 0.35 ms of the kernel's event, and within 0.06 ms at the median, as `gilrs` did. Its share of the delay is too small to feel. Windows is not measured.
