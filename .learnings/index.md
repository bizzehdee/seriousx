# Learnings

Results of verified assumptions (A1 to A10) and hardware checks are in [`docs/decisions/`](../docs/decisions/), not here.

| File | Covers | Read when |
|---|---|---|
| [cargo-package-named-core.md](cargo-package-named-core.md) | Why every package is named `seriousx-<directory>` and not after its directory. | Adding or renaming a crate. |
| [cargo-lints-inheritance-warning.md](cargo-lints-inheritance-warning.md) | Cargo warns about a workspace member that has no `[lints]` table. | Adding a crate, or changing `[workspace.lints]`. |
| [reqwest-013-features.md](reqwest-013-features.md) | The `reqwest` features the workspace names, and what is unverified about the Linux build. | Changing the `reqwest` pin or its features, or diagnosing a Linux build failure. |
| [working-files-are-crlf.md](working-files-are-crlf.md) | Working files have CRLF on Windows, so a pattern edit must match `\r?\n`. | Writing a script that edits repository files by pattern. |
| [wiremock-header-matcher-splits-on-commas.md](wiremock-header-matcher-splits-on-commas.md) | `wiremock`'s `header` matcher never matches a value with commas; use `headers`. | Writing a test that matches a request header. |
| [windows-credential-read-after-write.md](windows-credential-read-after-write.md) | A Windows keyring test can fail at times: a read reports "no entry" right after a write. Cause unconfirmed (bug B1). | A `keyring_store` test fails, or changing `KeyringStore`. |
| [linux-checks-through-wsl.md](linux-checks-through-wsl.md) | How to run the Linux checks through WSL from Git Bash: a script file, the path conversion, the target directory, and what WSL lacks. | Running a build or a test on Linux, or reading a Linux result. |
| [reqwest-header-appends.md](reqwest-header-appends.md) | `reqwest` appends a header that is set twice; set a content type before `json`. | Building a request that sets a header `reqwest` can also set. |
| [serde-json-value-sorts-keys.md](serde-json-value-sorts-keys.md) | `json!` and `to_value` sort the keys of an object; `to_string` on a struct keeps the field order. | Writing a JSON text whose key order must match a reference. |
| [cargo-lock-counts-unbuilt-packages.md](cargo-lock-counts-unbuilt-packages.md) | `Cargo.lock` gains more entries than `cargo tree` shows, because it also resolves features and targets that are not built. | Telling the owner how many packages a new dependency adds. |
| [cargo-warns-about-unused-dependencies.md](cargo-warns-about-unused-dependencies.md) | `cargo` warns about a pin or dependency that nothing uses, so a pin enters with its first use. | Adding an approved dependency to the workspace manifest or to a crate. |
| [wgpu-device-equality-ignores-instance.md](wgpu-device-equality-ignores-instance.md) | `wgpu` compares devices by an index that each instance counts on its own. | Comparing `wgpu` devices, or testing a check that a texture belongs to a device. |
| [stop-a-window-app-with-timeout.md](stop-a-window-app-with-timeout.md) | Run a window program for a set time from Git Bash with `timeout`; a kill by the ID from `/proc` missed once. | Running `seriousx play` or another window program in a check. |
| [keyring-test-passes-without-secret-service.md](keyring-test-passes-without-secret-service.md) | A keyring test passes on Linux without a Secret Service; how to see on the bus whether it ran, and that it does run with GNOME Keyring. | A `keyring_store` test passes on Linux, or judging whether the Secret Service path is verified. |
| [udev-tags-keyboard-interfaces-as-joysticks.md](udev-tags-keyboard-interfaces-as-joysticks.md) | On Linux a keyboard's interface can be a joystick to udev and a gamepad to `gilrs`, and the controls that tell it apart. | Choosing which input device to follow, or working on the controller layer. |
| [console-changes-picture-size-at-session-start.md](console-changes-picture-size-at-session-start.md) | The console changed the picture size twice in the first frames of a session. | Writing code or a test that depends on the picture size. |
| [dashboard-takes-no-mouse.md](dashboard-takes-no-mouse.md) | The dashboard takes no mouse, even one plugged into the console; the client's mouse works in Edge. | Working on keyboard and mouse input, or a report that the mouse does nothing. |
| [gilrs-driver-mapping-on-linux.md](gilrs-driver-mapping-on-linux.md) | A Linux pad that `gilrs` has no SDL mapping for: triggers as `LeftZ` and `RightZ`, no axis value before the first event, and X and Y swapped with `xpad`. | Reading a gamepad through `gilrs`, or diagnosing a button or trigger that does nothing on Linux. |
| [egui-keyboard-focus-is-any-widget.md](egui-keyboard-focus-is-any-widget.md) | egui's "wants keyboard input" is true for any focused widget; hold keys back from the console only while a text field has focus. | Adding a text field or a control over the video, or changing which input reaches the console. |
