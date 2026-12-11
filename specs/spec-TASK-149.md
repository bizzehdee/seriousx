# T149: The Linux backend

## Source

- [Phase 11](../tasks/task_phase_11.md); the kernel's input interface (`linux/input.h`, through `libc`); the `xpad` driver's layout and the [learning](../.learnings/gilrs-driver-mapping-on-linux.md) on its X and Y.

## Behaviour

- The `/dev/input/event*` devices that report a gamepad's buttons (`BTN_GAMEPAD`), found at start and through `inotify` on `/dev/input`, read with `epoll`; each opened read-write for rumble, or read-only when that is refused.
- Its name (`EVIOCGNAME`), IDs (`EVIOCGID`), and axis ranges (`EVIOCGABS`), normalised to the `Reading`'s ranges.
- A controller the kernel lays out as an Xbox controller (`xpad`'s and `hid-microsoft`'s codes) is read directly, guide from `BTN_MODE`; any other through T147's database with SDL's Linux GUID.
- Rumble: an `FF_RUMBLE` effect uploaded with `EVIOCSFF` and played with an `EV_FF` event; the trigger motors are T150's.
- The unsafe code: the `ioctl`s, `epoll` and `inotify` calls, each with its reason.

## Tests

- Unit tests of the decoding of input events into a `Reading`, the axis normalisation, and the device filter.
- The build and the tests in WSL; on the Linux target machine with the owner's controller, the owner's run.

## Done when

- The checks pass; the owner's run on Linux is reported, or named as still to come.
