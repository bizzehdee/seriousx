# Steam, left running, asks GNOME for remote desktop when a stick moves

Established: 2026-12-12, on the Linux development machine (Ubuntu 26.04.1, GNOME on Wayland), during T154's measuring run.

Observed: with Steam running in the background and the wired Xbox pad connected, moving the right stick while `seriousx play` ran brought up GNOME's remote desktop permission request again and again. The session log had `xdg-desktop-portal-gnome` lines "Failed to associate portal window with parent window" and "Failed to stop screen cast session: ... Session not started", eight times from 16:47:28 to 16:48:39 and none earlier that day. They stopped when Steam was closed (Steam's "Shutdown" at 16:48:45), and the owner saw the requests stop.

Not the client's: SeriousX has no remote desktop, screen cast or input-injection code, and no dependency that brings one (checked in the code and `cargo tree`). It opens the controller's devices read-only.

The likely cause, inferred and not confirmed from Steam's own log: Steam Input's desktop layout, which turns the right stick into mouse movement, asks the Remote Desktop portal for leave to inject input on Wayland.

So:

- Close Steam, or turn off Steam Input for Xbox controllers in Steam's controller settings, before a controller test or a measuring run on Linux.
- A report of system dialogs or keys while a controller is used: look for Steam first, with `ps` and the user journal's portal lines.
