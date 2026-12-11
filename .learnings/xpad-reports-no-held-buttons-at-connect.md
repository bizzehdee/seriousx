# An Xbox One pad on xpad reports no button held while it connects

Established: 2026-12-11, on Ubuntu with kernel 7.0 and a PDP Wired Controller for Xbox Series X (`0e6f:02ed`) on USB, with a raw reader outside SeriousX (B24, T145).

- The owner held A and d-pad up while plugging the pad in, and for 3 seconds after. A reader that opened the device 51 ms after the kernel created it read nothing held with `EVIOCGKEY` and the hat at 0, and got no event in the next 8 seconds, not even the release.
- So the kernel never learns of a button held through the connection, and its release makes no event either, since the state is already "released".
- The native reader's read of the whole state at open (B24) therefore cannot be shown with this pad. A pad that reports its whole state in its first report is needed for that.

Read when checking what a controller reports at connect, or judging B24's check.
