# Gamepad desk check: SDL3 or `gilrs`

Checked on 2026-12-10 by reading the releases' source in the `cargo` registry cache, by resolving `gilrs` in a copy of the workspace outside the repository, and by reading the reference's input code at commit `a6511a64`. Nothing was built and no gamepad was read.

## What the reference does

From `src/channel/input/packet.ts`, `src/channel/input.ts`, `src/channel/input/queue.ts`, `src/channel/control.ts` and `src/input/gamepad.ts`:

- A gamepad frame holds the gamepad's index, 15 buttons as a bit mask (Nexus, Menu, View, A, B, X, Y, the four directions, both shoulders, both stick clicks), four stick axes as signed 16-bit values with the Y axes inverted, two triggers as unsigned 16-bit values, and two fixed "physicality" words. Sticks get a dead zone of 0.2.
- When a gamepad is attached, the control channel sends `gamepadChanged` with `wasAdded: true` for its index; when detached, `false`. The handshake sends both for index 0, which the client already does.
- Rumble arrives on the input channel as a Vibration report: the gamepad's index, the four motors in percent (left, right, left trigger, right trigger), a duration, a delay and a repeat count.
- The reference polls the gamepad every 16 ms and sends gamepad frames together with the metadata of a shown video frame, not on their own. [Protocol](../protocol.md) asks the client to send each change at once instead; whether the console accepts input packets without metadata is not known.
- View and Menu held together stand for the Nexus button, for gamepads without one.

## The candidates

| | SDL3 (`sdl3` 0.23.0, `sdl3-sys` 0.7.4) | `gilrs` 0.11.2 |
|---|---|---|
| Newest release | 2026-11-28 | 2026-05-30; repository active on 2026-12-06 |
| Licence | MIT; SDL itself Zlib | MIT or Apache-2.0 |
| Downloads | 0.4 million | 11 million |
| Native library | SDL3, found with `pkg-config` or vcpkg, or built from source with CMake | None on Windows (Windows.Gaming.Input through the `windows` crate); on Linux `libudev` through `libudev-sys` |
| Rumble | Both motors and, on Xbox gamepads, the trigger motors | Both motors only (`set_ff_state(strong, weak, …)` on both platforms) |

So SDL3 cannot be built on either development machine today: Windows has no CMake and no vcpkg, and Ubuntu 24.04 ships no SDL3 package that the agent knows of (not verified). `gilrs` builds on Windows as it is, and on Linux once `libudev-dev` is installed.

## Size of the tree (`gilrs`)

Measured in a copy of the workspace at commit `3c128c2`: 9 entries added to `Cargo.lock`. Built on Windows: `gilrs`, `gilrs-core`, `vec_map`. Built on Linux: those and `inotify`, `inotify-sys`, `libudev-sys`, `nix`. Licences: MIT, Apache-2.0, ISC, or a choice among them.

## Advisories

The [OSV query](../../research/sources/osv-m6-gilrs-tree-2026-12-10.json) of the 9 added packages: no result.

## The development machines

| | Windows | WSL |
|---|---|---|
| `libudev-dev`, for `gilrs` on Linux | Not needed | Absent (`pkg-config` finds no `libudev`) |

WSL has no gamepad, so on Linux only the build can be checked before the target machine.

## Not verified

- Whether Windows.Gaming.Input gives input to a window that does not have the focus.
- SDL3 packages on Ubuntu 24.04.

## Decision

The owner decided on 2026-12-10:

- **`gilrs` 0.11.2**, `gilrs = "=0.11.2"`, with its default features. It replaces SDL3, which the stack named first. Rumble reaches the two main motors; the trigger motors get none.
- **The owner installs `libudev-dev`** in WSL and on the Linux target machine; the CI runners get it in T66's way.
- **Each change of the gamepad's state is sent at once**, as [Protocol](../protocol.md) says, not with the metadata of the next shown frame as the reference does. If the console turns out to ignore input packets without metadata, the client adds it.
- Found on 2026-12-10, from the owner's first run: the console answers input packets sent without frame metadata.
