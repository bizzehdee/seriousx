# A new client action's default key can clash with a key already saved

Established: 2026-12-19 (#207), adding "Save an instant replay" with F9 by default.

The `[keys]` table is checked as a whole when the configuration loads (`KeysSection::try_from` in `crates/app/src/config.rs`). Two actions on one binding make the file invalid, and SeriousX does not start. Before #207, a user could give F9 to another action. With the replay's default of F9, that file would have stopped loading after the update, though the user changed nothing. The existing test `loads_the_keys_table` did exactly that: it put the overlay on F9.

So when the file names no key for an action added later, its default must not clash. The owner chose that the replay take F9, or else the first of F8, F7, F6, F5, F4, F3, F2, F1 and F12 that no other action has (`KeyBindings::free_binding`, from the action's `fallback_keys`). The settings window then saves that key, since it differs from F9.

The screenshot key (#208) does the same with F12, then F11 down to F1. In `KeysSection::try_from` the fallbacks run in turn, the replay first, and only for an action the file names no key for, so that a fallback never takes a key the file gives another action. Give the next action with a default key its own `fallback_keys`, a place in that order, and a test with a file that gives its default to another action.
