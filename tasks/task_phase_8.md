# Phase 8: UI (M7)

## Goal

Build the sign-in screen, console picker, stream view and sign-out. This phase delivers the [User interface](../docs/features.md#user-interface). The owner must run the acceptance test against the real console.

## Tasks

- [ ] T78: Start-up flow in `app`: the console picker when the stored refresh token refreshes, the sign-in screen in every other case.
- [ ] T79: Sign-in screen: the URL and the code of `AuthState::AwaitingUser`, and the reason when the sign-in fails or the code expires.
- [ ] T80: Console picker: the list of consoles, and a session start on the selected console.
- [ ] T81: Stream view: the video with the latency overlay, a control that ends the session, and the reason when a session ends.
- [ ] T82: Sign-out control that deletes the stored refresh token and returns to the sign-in screen.
- [ ] T83: The name "SeriousX" in the title of every window.
- [ ] T84: Acceptance run: a new user goes from first start to a running stream without the command line. Needs the owner.

## Done when

- A new user can go from first start to a running stream without the command line.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Added | Tasks T78 to T84 drafted. |
| 2026-12-10 | Created | Goal and done conditions from milestone M7 of the owner's handover. |
