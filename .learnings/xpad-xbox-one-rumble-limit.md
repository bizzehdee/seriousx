# Xbox One pads on xpad drop rumble above 100, and xpad sends up to 127

Established: 2026-12-11, on Ubuntu with kernel 7.0 and a PDP Wired Controller for Xbox Series X (`0e6f:02ed`) on USB, by direct `FF_RUMBLE` calls and a `usbmon` capture (#192).

- `xpad` sends an Xbox One-family pad a rumble packet `09 00 <seq> 09 00 0f <lt> <rt> <strong> <weak> ff 00 ff`, with each body motor's strength the effect's magnitude divided by 512: 0 to 127.
- The pad rumbles at 100 (`0x64`) and ignores the packet at 101 (`0x65`) and above. So any magnitude above `0xC9FF`, about 78 % of full, is silently lost: the upload and the play succeed and nothing moves. Chrome's and Steam's rumble tests fail the same way at full strength.
- Games seldom ask for more than that, so rumble through `gilrs` looked fine until a test asked for full strength.
- These pads' USB interface is class `ff`, subclass `47`, protocol `d0`, readable under `/sys/class/input/<event>/device/device/` with the `driver` link. SeriousX caps full strength at `100 * 512` for them.
- Under lockdown (Secure Boot), root cannot read `/sys/kernel/debug/usb/usbmon/`; `tcpdump -i usbmon1` still captures, after `modprobe usbmon`.

Read when rumble does not work on Linux, or when changing how a motor's strength becomes a magnitude.
