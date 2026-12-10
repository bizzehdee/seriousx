# T124: Sign-in link and code

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md). The owner's feedback on T79, 2026-12-10.
- Features served: [User interface](../docs/features.md#user-interface).
- Desk check and decision: [link and clipboard](../docs/decisions/m7-link-and-clipboard-desk-check.md): `egui-winit`'s `links` feature and `arboard` 3.7.0 without default features.

## Scope

In scope:

- The address on the sign-in screen as a link that opens in the system's browser, only when it begins with `https://`.
- A button that copies the code to the system's clipboard, as text.
- The way back from the draw thread to the window thread for `egui`'s platform output: copy and open commands, and the pointer's shape.

Out of scope:

- Copying anything else, and pasting.
- Images on the clipboard.

## Units of work

1. **Dependencies.** In the workspace: `egui-winit` with the feature `links`; `arboard = { version = "=3.7.0", default-features = false }`, used by `app`. `docs/stack.md` names them, with a revision row. Done when the workspace builds with `--locked` after the lock file is updated and gains only `arboard`, `clipboard-win`, `error-code` and `webbrowser`.
2. **Output to the window.** The draw thread sends `egui`'s platform output to the window thread through the event loop's proxy, when it holds a command or the pointer's shape changed. The window thread takes the copy commands out and copies their text with `arboard`, which it keeps for the life of the window; drops each open command whose address does not begin with `https://`, with a warning that names no address; and passes the rest to `egui_winit::State::handle_platform_output`. Neither the code nor the copied text is logged. Tests: the filtering of commands (copy taken out and handed on, an `https` link kept, any other address dropped, other commands kept). Done when they pass.
3. **Screen.** On the sign-in screen, an `https` address is drawn as a link and any other as text, and a "Copy the code" button copies the code and then reads "Copied" for that code. Done when the workspace checks pass.
4. **Documents and owner check.** `docs/features.md`, with a revision row. The owner, on Linux: after `seriousx sign-out`, `seriousx`: a click on the address opens it in the browser; "Copy the code" puts the code on the clipboard, where it can be pasted into the browser's page; the sign-in completes. Done when the owner reports these.

## Done when

- The tests of unit 2 pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check of unit 4 is reported.
- T124 is ticked.
