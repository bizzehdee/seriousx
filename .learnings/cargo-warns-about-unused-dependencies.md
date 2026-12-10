# `cargo` warns about a dependency that nothing uses

Established: 2026-12-10, with `cargo` 1.100 (T48).

`cargo` 1.100 writes a warning for an entry of `[workspace.dependencies]` that no member refers to ("unused workspace dependency"), and for a dependency of a crate that its code never names ("unused dependency").

Observed: the six pins the owner approved for phase 5 were added to the workspace manifest at once. `cargo check` warned about the five that no crate used yet.

So:

- Add an approved pin with the task that first uses it, not when it is approved. Record the approval in the decision record instead.
- A dependency cannot be added one commit before the code that uses it.
