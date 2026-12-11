# Phase 8: UI (M7)

## Goal

Build the sign-in screen, console picker, stream view and sign-out. This phase delivers the [User interface](../docs/features.md#user-interface), the [Window modes](../docs/features.md#window-modes), the [Settings window](../docs/features.md#settings-window) and the [Title of the running game](../docs/features.md#title-of-the-running-game). The owner must run the acceptance test against the real console.

## Tasks

The tasks are listed in the order the owner chose: the flow first, the acceptance run last ([UI decision record](../docs/decisions/m7-ui-structure.md)).

- [x] T78: Start-up flow in `app`: the console picker when the stored refresh token refreshes, the sign-in screen in every other case. [Spec](../specs/spec-TASK-78.md) [Summary](../summaries/summary-TASK-78.md)
- [x] T79: Sign-in screen: the URL and the code of `AuthState::AwaitingUser`, and the reason when the sign-in fails or the code expires. [Spec](../specs/spec-TASK-79.md) [Summary](../summaries/summary-TASK-79.md)
- [x] T124: Sign-in link and code: the sign-in screen's address opens in the system's browser when clicked, and a button copies the code to the clipboard, as the owner asked after T79. Dependencies in the [desk check](../docs/decisions/m7-link-and-clipboard-desk-check.md). [Spec](../specs/spec-TASK-124.md) [Summary](../summaries/summary-TASK-124.md)
- [x] T80: Console picker: the list of consoles with their power state, and a session start on the selected console. With more than one console the user selects one; with one console it is selected without asking. [Spec](../specs/spec-TASK-80.md) [Summary](../summaries/summary-TASK-80.md)
- [x] T81: Stream view: the video with the latency overlay, a control that ends the session, and the reason when a session ends. [Spec](../specs/spec-TASK-81.md) [Summary](../summaries/summary-TASK-81.md)
- [x] T82: Sign-out control that deletes the stored refresh token and returns to the sign-in screen. [Spec](../specs/spec-TASK-82.md) [Summary](../summaries/summary-TASK-82.md)
- [x] T83: The name "SeriousX" in the title of every window. [Spec](../specs/spec-TASK-83.md) [Summary](../summaries/summary-TASK-83.md)
- [x] T121: Loading screen: from the moment the window opens until the first picture of the console, the window shows the app's logo, the name "SeriousX", "Loading" and a spinner, in place of the blank window of today. No logo exists yet; the owner provides or approves one. It can show the stage of T118 beneath. [Spec](../specs/spec-TASK-121.md) [Summary](../summaries/summary-TASK-121.md)
- [x] T118: Session progress in the UI: each stage of a session start (starting, ready, connecting, connected) with how long it took, and the reason when a stage fails, as `seriousx session` and `seriousx record` print them. [Spec](../specs/spec-TASK-118.md) [Summary](../summaries/summary-TASK-118.md)
- [x] T117: Recording in the stream view: a control that starts and stops writing the console's video to an H.264 file that the user names, as `seriousx record` does. An existing file is never overwritten. [Spec](../specs/spec-TASK-117.md) [Summary](../summaries/summary-TASK-117.md)
- [x] T110: Window modes: windowed, and a borderless window that fills the screen. F11 switches between the two. [Spec](../specs/spec-TASK-110.md) [Summary](../summaries/summary-TASK-110.md)
- [x] T113: Decision record for the name of a title: the `/streaming/properties/titleinfo` message carries a title ID and an application ID and no name, so the record states where the reference projects get the name from. [Spec](../specs/spec-TASK-113.md) [Summary](../summaries/summary-TASK-113.md) [Record](../docs/decisions/m7-title-name.md)
- [x] T114: Window title "SeriousX - <title>": it follows each `titleinfo` message, and it is "SeriousX" alone while no title is known. [Spec](../specs/spec-TASK-114.md) [Summary](../summaries/summary-TASK-114.md)
- [x] T111: Settings window: it shows the client's options, changes them and stores them in the configuration file.
- [x] T112: Key bindings in the settings window: the key of each action of the client, F11 among them, and the keys of the mapping that T107 decides, when it decides one.
- [x] T119: Overlay key binding: the key that hides and shows the delay overlay is an action in the key bindings of T112, F3 by default, stored in the configuration file and changed in the settings window. Today F3 is fixed in the code.
- [x] T120: Controller button remapping in the settings window: each button of the controller can be set to send another of the console's buttons, stored in the configuration file, with a way back to the default mapping.
- [x] T84: Acceptance run: a new user goes from first start to a running stream without the command line. Needs the owner. [Summary](../summaries/summary-TASK-84.md)

## Done when

- A new user can go from first start to a running stream without the command line.
- F11 switches the stream window between windowed and filling the screen.
- An option changed in the settings window is in effect after a restart of the client.
- Everything the command line does for a user, the UI does too: sign-in, sign-out, the console list, a session start and end, and recording.
- The window title names the running game.

## Open questions


## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-11 | Changed | T84 is done, from the owner's run in T87; the phase is done. |
| 2026-12-11 | Changed | Ticked T120, controller button remapping on an outline of the controller, which also fixed B8; two of its owner checks are unverified (see its summary). |
| 2026-12-10 | Changed | Ticked T119: the overlay's key is the third key binding, F3 by default. |
| 2026-12-10 | Changed | Ticked T112, key bindings: the next window mode and letting go of the pointer, as the owner chose; T107 decided no mapping whose keys need binding. |
| 2026-12-10 | Changed | Ticked T111, the settings window, and closed the open question on its options: the input device, the window mode, the decoder, the renderer, the present mode and the recordings folder, as the owner chose. |
| 2026-12-10 | Changed | T114 done: the running title in the window title; no text in the bar on GNOME Wayland, as the owner kept. |
| 2026-12-10 | Changed | T113 done; the open question on the name's source closed: the owner chose Xbox Live's TitleHub for T114. |
| 2026-12-10 | Changed | T110 done: the window modes; exclusive full screen unverified. |
| 2026-12-10 | Changed | Closed the open question on exclusive full screen: the owner chose it as a third mode (T110). |
| 2026-12-10 | Changed | T117 done: recording in the stream view. |
| 2026-12-10 | Changed | T118 done: the stages of a session start with their times. |
| 2026-12-10 | Changed | T121 done: the loading screen with the logo. |
| 2026-12-10 | Changed | The logo's open question is closed: the owner chose a circle, red and green, with "SX" (T121). |
| 2026-12-10 | Changed | T83 done: the title, and the application name on Linux. |
| 2026-12-10 | Changed | T82 done: the sign-out control on the console picker. |
| 2026-12-10 | Changed | T81 done: the "End session" bar and the reason a session ended. |
| 2026-12-10 | Changed | T80 done: the console picker, and sessions started from it in the same window. |
| 2026-12-10 | Changed | T124 done: the sign-in link opens in the browser and the code can be copied. |
| 2026-12-10 | Added | T124: a clickable sign-in link and a button that copies the code, as the owner asked after T79. |
| 2026-12-10 | Changed | T79 done: the sign-in screen with the code, the minutes left and the reason of a failure. |
| 2026-12-10 | Changed | T78 done: `seriousx` alone opens the UI on the screen that the stored sign-in gives. |
| 2026-12-10 | Changed | The tasks are in the order the owner chose, with the UI's structure in a decision record. |
| 2026-12-10 | Added | T121: a loading screen while the window waits for the console's first picture, as the owner asked, and an open question for its logo. |
| 2026-12-10 | Added | T120: controller button remapping, as the owner asked. |
| 2026-12-10 | Added | T119: the overlay's key as a key binding, as the owner asked. |
| 2026-12-10 | Added | T117 and T118, and a done condition: every user action of the command line has a UI equivalent, as the owner asked. |
| 2026-12-10 | Changed | T80: with more than one console the user selects one, as the owner asked. |
| 2026-12-10 | Added | T110 to T114: window modes, the settings window, key bindings and the title of the running game, as the owner asked, with three done conditions and three open questions. |
| 2026-12-10 | Added | Tasks T78 to T84 drafted. |
| 2026-12-10 | Created | Goal and done conditions from milestone M7 of the owner's handover. |
