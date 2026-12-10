# T119: The delay overlay's key as a key binding

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): the key that hides and shows the delay overlay is an action in the key bindings of T112, F3 by default, stored in the configuration file and changed in the settings window. Today F3 is fixed in the code.
- T112's bindings and their rules ([spec](spec-TASK-112.md)), as the owner chose them.
- Features served: [Latency overlay](../docs/features.md#latency-overlay), [Settings window](../docs/features.md#settings-window).

## Behaviour

- A third action, "Show or hide the delay overlay", F3 by default, after the two of T112 in the settings screen's "Keys" part, with its button and "Default".
- It follows T112's rules: it acts when its key is pressed with exactly its modifiers held, on every screen, not while a text field has focus or a binding is being set; the press that makes it act is not sent to the console. F3 with a modifier no longer shows or hides the overlay unless bound so. F3, once unbound, does nothing, as it has no virtual-key code.
- Save refuses two of the three actions on the same binding, with "<action> and <action> have the same key."; the refusal of F3 for the other actions goes, since the overlay's binding is now one of the three.
- Stored as `show_overlay` in the `[keys]` table; at its default the key is removed. A file with `show_overlay` on the same binding as another action is invalid.

## Units of work

1. **Bindings.** `key_bindings.rs`: the action, its default and name; `KeyBindings` gains it; the check for the same binding covers the three, and the overlay check goes. `config.rs` and `config_edit.rs`: `show_overlay`. Tests: the default and the text; each pair on one binding is refused; the key loads, and is removed at the default.
2. **Window.** `play.rs`: the fixed F3 goes; the overlay is shown or hidden by the action. Test: the action is matched from its binding.
3. **Documents and owner check.** `docs/features.md` with a revision row. The owner, on Linux: sets the overlay's key to another key, saves, and the overlay shows and hides with it in a session and after a restart; F3 then does nothing; the overlay's key on the window mode's binding is refused. Done when the owner reports it.

## Done when

- The tests pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check above is reported.
