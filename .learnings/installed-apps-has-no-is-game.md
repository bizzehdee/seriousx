# The installed list marks games with `contentType`, not `isGame`

Established: 2026-12-21, from a probe of the real answer on the owner's account (#222). Record: [My library](../docs/decisions/library.md).

- `xbox-webapi-python`'s model of `GET /lists/installedApps` has a boolean `isGame`. The owner's console sent no `isGame` on any of its 33 entries. `contentType` was there on every entry, as "Game", "App" or "Dlc".
- Reading a missing `isGame` as false (`#[serde(default)]`) dropped every entry, so the library showed "The console lists no games." with no error. The list request itself succeeded.
- Add-ons ("Dlc") had a `parentId` and no `titleId` or `aumid`, so a filter on those fields alone would also drop them.
- So the client keeps an entry when `contentType` is "Game" or `isGame` is true (`console_library.rs`).
- The list's log lines are at info level, and the log (`logging.rs`) shows only warnings unless `--verbose` is given. Even then they name only the answer's code, never its entries. To see what the service sent, use a temporary probe that prints only field names, value types and counts, never titles or IDs, and remove it after.
