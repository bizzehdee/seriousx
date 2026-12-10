# T124: Sign-in link and code

## Spec

[spec-TASK-124](../specs/spec-TASK-124.md)

## Work carried out

1. **Dependencies.** `egui-winit` with its `links` feature, and `arboard` 3.7.0 without default features, as the owner chose from the [desk check](../docs/decisions/m7-link-and-clipboard-desk-check.md). `Cargo.lock` gained `arboard`, `clipboard-win`, `error-code` and `webbrowser`, and nothing else. `docs/stack.md` names them.
2. **Output to the window.** `UiDraw::run` gives `egui`'s platform output, and the draw thread sends it to the window thread through the event loop's proxy, boxed, when it holds a command or the pointer's shape changed. The window's user event is now `ToWindow`, with `Ended` and `Output`. In `crates/app/src/platform_output.rs`, `take_commands` takes the copies out for `SystemClipboard`, which opens `arboard` at the first copy and keeps it, and drops each link that is not an `https` address with a warning that names no address; `egui_winit::State::handle_platform_output` applies the rest, opening links and setting the pointer's shape.
3. **Screen.** The sign-in address is a link when it is an `https` address and text otherwise, and "Copy the code" copies the code and then reads "Copied".
4. **Documents.** `docs/features.md`, with a revision row.

## Deviations from the spec

- `ToWindow::Output` holds the output in a `Box`: `clippy` refuses an enum whose variants differ this much in size.
- The owner reported that the link and the clipboard work. That the sign-in then completed was not reported, and was not checked, since `seriousx sign-in` would print a new code if none was stored. If no sign-in is stored, the next `seriousx` shows the sign-in screen.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 445 passed, 0 failed, 4 ignored (442 before; 3 new).
- The owner, on Linux (GNOME 50 on Wayland): after `seriousx sign-out`, `seriousx`: a click on the address opened it in the browser, and the copied code pasted into the page. So `arboard`'s X11 clipboard reaches Wayland programs on this desktop, which the desk check had left unverified.

## Follow-up

None.
