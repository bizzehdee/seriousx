# Keeping the screen awake during a session

For the feature "Screen kept awake in a session" (#203). Retrieved 2026-12-15. The freedesktop and Microsoft pages are archived in `research/sources/keep-awake-2026-12-15/`; the portal's interface files are cited, not kept: `data/org.freedesktop.portal.Inhibit.xml` and `data/org.freedesktop.portal.Request.xml` of <https://github.com/flatpak/xdg-desktop-portal> at tag 1.22.1, commit `1d20fadc304f6601452b5db65ed91197dba77041`.

## Linux: the desktop portal

From `org.freedesktop.portal.Inhibit` (xdg-desktop-portal 1.22.1, interface version 3):

- Call `Inhibit(s window, u flags, a{sv} options) -> o handle` on `org.freedesktop.portal.Desktop`, object `/org/freedesktop/portal/desktop`.
- `flags`: 1 logout, 2 user switch, 4 suspend, 8 idle. Idle (8) is what the screen-off and automatic-suspend timers wait on; suspend (4) would also block a suspend the user asks for.
- `window` is an identifier for the window; an empty string is allowed. Options: `reason` (`s`, shown to the user) and `handle_token` (`s`, last element of the handle's path).
- The inhibition lasts until `org.freedesktop.portal.Request.Close()` is called on the returned handle.

## Linux: the fallback

From the freedesktop "Idle Inhibition Service" draft (published 2026-11-20 on specifications.freedesktop.org, version 0.1):

- Name `org.freedesktop.ScreenSaver`, object `/org/freedesktop/ScreenSaver`, interface `org.freedesktop.ScreenSaver`.
- `Inhibit(s application_name, s reason_for_inhibit) -> u cookie`; `UnInhibit(u cookie)`.
- Inhibition stops at `UnInhibit` "or the application disconnects from the D-Bus session bus (which usually happens upon exit)". It stops the consequences of idleness only: "A user action asking for any of those states would obviously be acted upon witout [sic] delay."

## Windows: power requests

From Microsoft Learn (`PowerCreateRequest`, `PowerSetRequest`, `REASON_CONTEXT`):

- `PowerCreateRequest(&REASON_CONTEXT)` gives a handle, or `INVALID_HANDLE_VALUE` on failure. The reason is a simple string (`POWER_REQUEST_CONTEXT_SIMPLE_STRING`), only read by the call.
- `PowerSetRequest(handle, PowerRequestDisplayRequired)` keeps the display on; Microsoft says `PowerRequestSystemRequired` "must be taken in addition" so that the system does not sleep either.
- Requests end on a user-initiated sleep (power button, lid close, Start menu Sleep). Clear each with `PowerClearRequest`, then `CloseHandle`.
