# The portal answers an inhibit request before the desktop holds it

Established: 2026-12-15, on the Linux development machine (Ubuntu, GNOME Shell 50.1 on Wayland), while building #203.

Observed: `org.freedesktop.portal.Inhibit.Inhibit("", 8, {reason})` returned its request handle in 0.6 to 1.5 ms, and `org.gnome.SessionManager.IsInhibited(8)`, asked at once on another connection, was still `false` in three runs out of three. It turned `true` 0.7 to 1.4 ms later. After `org.freedesktop.portal.Request.Close` on the handle returned, `IsInhibited(8)` was already `false`. Measured with a scratch Python script on Gio; the first version of the ignored test `gnome_holds_off_idleness_while_held_and_not_after` in `crates/keep-awake/src/linux.rs` failed on it.

So:

- A hold that the portal accepted is in place a moment later, not when the call returns. A check of the desktop's state polls; the ignored test waits up to 2 seconds.
- GNOME took the portal's idle inhibition from an unsandboxed program with an empty window identifier and no application ID: the session manager listed it among its inhibitors.
- The same session bus also offers `org.freedesktop.ScreenSaver.Inhibit`; the client uses it only when the portal refuses.
