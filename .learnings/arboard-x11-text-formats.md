# arboard offers text formats on X11 that it does not give

Established: 2027-01-01, from a copied code that could not be pasted (#299).

- `arboard` 3.7.0 lists `UTF8_STRING`, `text/plain;charset=utf-8` and `text/plain;charset=UTF-8`, but answers only a request for `UTF8_STRING`. What a paste gives depends on the format the other program asks for, so a test with one program proves little. GNOME writes "Could not fetch selection data: Format text/plain;charset=UTF-8 not supported" to the user's journal. Known upstream: https://github.com/1Password/arboard/issues/260, with a fix proposed in pull request 261.
- So `crates/app/src/x11_clipboard.rs` holds copied text on Linux, and `arboard` is only in the Windows build. Its test on a real display is ignored by default, as it takes the clipboard: see the comment there.
- The feature `wayland-data-control` is no way round it on GNOME: Mutter 50.1 does not offer that protocol.
