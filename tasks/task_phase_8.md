# Phase 8: UI (M7)

## Goal

Build the sign-in screen, console picker, stream view and sign-out. This phase delivers the [User interface](../docs/features.md#user-interface), the [Window modes](../docs/features.md#window-modes), the [Settings window](../docs/features.md#settings-window) and the [Title of the running game](../docs/features.md#title-of-the-running-game). The owner must run the acceptance test against the real console.

## Tasks

- [ ] T78: Start-up flow in `app`: the console picker when the stored refresh token refreshes, the sign-in screen in every other case.
- [ ] T79: Sign-in screen: the URL and the code of `AuthState::AwaitingUser`, and the reason when the sign-in fails or the code expires.
- [ ] T80: Console picker: the list of consoles with their power state, and a session start on the selected console. With more than one console the user selects one; with one console it is selected without asking.
- [ ] T81: Stream view: the video with the latency overlay, a control that ends the session, and the reason when a session ends.
- [ ] T82: Sign-out control that deletes the stored refresh token and returns to the sign-in screen.
- [ ] T83: The name "SeriousX" in the title of every window.
- [ ] T84: Acceptance run: a new user goes from first start to a running stream without the command line. Needs the owner.
- [ ] T110: Window modes: windowed, and a borderless window that fills the screen. F11 switches between the two.
- [ ] T111: Settings window: it shows the client's options, changes them and stores them in the configuration file.
- [ ] T112: Key bindings in the settings window: the key of each action of the client, F11 among them, and the keys of the mapping that T107 decides, when it decides one.
- [ ] T113: Decision record for the name of a title: the `/streaming/properties/titleinfo` message carries a title ID and an application ID and no name, so the record states where the reference projects get the name from.
- [ ] T114: Window title "SeriousX - <title>": it follows each `titleinfo` message, and it is "SeriousX" alone while no title is known.

## Done when

- A new user can go from first start to a running stream without the command line.
- F11 switches the stream window between windowed and filling the screen.
- An option changed in the settings window is in effect after a restart of the client.
- The window title names the running game.

## Open questions

- Whether exclusive full screen is wanted as a third mode beside the borderless window. The owner decides.
- Which options the settings window holds. Proposed: input device, key bindings, window mode, present mode, decoder and renderer. The owner decides.
- Where the name of a title comes from. T113 gathers the evidence; a request to a Microsoft service that the client does not use yet needs the owner's decision.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Changed | T80: with more than one console the user selects one, as the owner asked. |
| 2026-12-10 | Added | T110 to T114: window modes, the settings window, key bindings and the title of the running game, as the owner asked, with three done conditions and three open questions. |
| 2026-12-10 | Added | Tasks T78 to T84 drafted. |
| 2026-12-10 | Created | Goal and done conditions from milestone M7 of the owner's handover. |
