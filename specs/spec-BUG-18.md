# B18: Back to windowed, the window keeps nearly the size of the screen

## Source

- Bug: B18 in [Bugs](../tasks/bugs.md).

## Diagnosis

Candidate 1 is tested by the fix: `ModeSwitch::set` gives `winit` no size when the window goes back to windowed, so the size comes from the system, which, after the three-mode cycle (windowed, fill the screen, exclusive, windowed), is the one it saved while the window filled the screen; a window that starts in full screen has no windowed size at all. Candidate 2 (a maximised state) is ruled out if the fix gives the earlier size.

## Behaviour

- When the window leaves windowed, `ModeSwitch` keeps its inner size and outer position.
- When it comes back to windowed, after `set_fullscreen(None)`, `ModeSwitch` asks for that size and position; when it never was windowed (it started in full screen), for the default size of the window (1280 by 720 logical pixels).
- The rule is in a pure type, `WindowedPlace`, so that it is tested without a window.

## Units of work

1. **Fix.** `window_mode.rs`, and the default size passed from `play.rs`. Tests: the place before the first full screen is the one restored after the whole cycle; a window that started full screen gets the default. Done when the checks pass on Windows and Linux.

## Done when

- The checks pass, and the owner reports that windowed comes back at its earlier size.
