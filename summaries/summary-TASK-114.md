# T114: The running title's name in the window title

## Spec

[spec-TASK-114](../specs/spec-TASK-114.md)

## Work carried out

1. **XUID.** `crates/auth/src/xbox.rs`: `XboxToken.xuid`, from the first `xui` claim's `xid`, kept only when it is 1 to 20 digits, and not in `Debug`. `crates/auth/src/error.rs` and `endpoints.rs`: `Service::XboxTitleHub` with the production address `https://titlehub.xboxlive.com`; `Endpoints::url` is public. A test of the XUID with and without `xid`, and with other text.
2. **Message.** New `crates/app/src/title_info.rs`: the title ID (eight hexadecimal digits) and the package family name of a `titleinfo` message. `live_session.rs`: `FrameSink::title`, called for each such message. Four unit tests, and a scripted session in `crates/app/tests/record.rs` whose sink is told of the title.
3. **Lookup.** New `crates/app/src/title_hub.rs`: requests A (by title ID, with the XUID) and B (batch by package name), with the contract version, the language and the `XBL3.0` authorization; the first title's name without control characters, cut to 100 characters; `Accept-Language` from the locale. Six tests with `wiremock` and the language.
4. **Window.** New `crates/app/src/window_title.rs`: the title text and `follow`, which shows the ID, then the name, keeps names for the session and shows no name that arrives after a newer title; three tests. `play.rs`: a task for each session that gets the web token from the token manager and asks TitleHub; `ToWindow::Title` sets the window's title on the window thread; the title is reset when the session ends.
5. **Documents.** `docs/features.md` with a revision row; the learning `.learnings/gnome-wayland-title-bar-has-no-text.md`.

## Deviations from the spec

- `serde_json` and `reqwest` became normal dependencies of the app crate, from dev-dependencies. Both were already workspace dependencies used by `auth` and `signalling`; `Cargo.lock` is unchanged.
- On GNOME Wayland the window's own title bar shows no text: phase 4 built `winit` with `wayland-csd-adwaita-notitle`. The title shows in Alt+Tab and the overview. The owner chose to keep it and close T114.
- The transport still logs "console message not handled" for `titleinfo` messages, which the app now handles; the log line names only the target.
- The owner's session had one title only: following a change of title and the reset to "SeriousX" after the session are checked by the tests, not seen.
- That TitleHub answered is inferred: the log of the run has no line that a lookup failed, and the owner saw the title in Alt+Tab. The log holds neither the name nor the ID.
- The run showed a console message target that the [console messages record](../docs/decisions/m3-console-messages.md) does not list: `/streaming/touchcontrols/showtitledefault`. It is not handled and needs nothing.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 529 passed, 0 failed, 4 ignored (513 before; 16 new).
- The owner, on GNOME (Wayland): the title shows in Alt+Tab, and not in the window's title bar (see above). The log: one `titleinfo` message, no failed lookup or token, the session stopped, no warning or error.

## Follow-up

None.
