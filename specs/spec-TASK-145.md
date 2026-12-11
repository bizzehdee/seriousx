# T145: Probes on the target machines

## Source

- [Phase 11](../tasks/task_phase_11.md); the [controller layer record](../docs/decisions/m9-controller-layer.md).

## Scope

- Windows, with the owner's controller and presses: `XInputGetStateEx`'s guide bit with the Game Bar setting on and off; whether Windows.Gaming.Input's `RawGameController` shows the guide button; the cost of a read every 1 ms. A throwaway probe in `target/`.
- Linux, on the Linux target machine: the evdev devices, names, IDs and events of the owner's controllers; whether the trigger motors answer a hidraw report over Bluetooth.
- The results in the record's "T145" section.

## Done when

- Both halves are recorded; what could not be run is named.
