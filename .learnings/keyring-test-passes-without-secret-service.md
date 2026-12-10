# A keyring test passes on Linux without touching the Secret Service

Established: 2026-12-10, on Ubuntu 26.04.1 with GNOME Keyring, by the code agent.

- **A pass proves nothing by itself.** `saves_loads_replaces_and_deletes` in `crates/auth/src/keyring_store.rs` returns early when `KeyringStore` reports `StoreError::Unavailable` on a system other than Windows. On a machine with no Secret Service, such as WSL, it passes without running a single assertion.
- **Check the bus to see whether it ran.** Run `dbus-monitor --session "destination='org.freedesktop.secrets'"` in the background, run `cargo test -p seriousx-auth --lib keyring_store`, then stop the monitor by its PID. A real run shows `OpenSession`, `CreateItem`, `SetSecret`, `GetSecret` and `Delete` calls, and the service name `seriousx-test-<pid>-round-trip`. No calls means the test returned early.
- **Observed on native Linux.** With `gnome-keyring-daemon` owning `org.freedesktop.secrets`, the test made 18 calls to the service, including one `CreateItem`, one `SetSecret`, two `GetSecret` and one `Delete`, and passed. So the Secret Service path of `KeyringStore` works on this machine. The test deletes its entry when it ends.
