# Windows Credential Manager: a read right after a write can report "no entry"

Established: 2026-12-10, with `windows-native-keyring-store` 1.1.0 on Windows 11.

A keyring unit test fails at times because a read reports `NoEntry` directly after a successful write of the same credential. The rate was about 6 in 1,400 runs of the test binary, in groups. See bug B1 in `tasks/bugs.md` for the evidence.

What is known:

- It is not caused by tests that run in parallel. It also happened with `--test-threads=1`.
- It did not happen in 6,000 write-then-read cycles of a throwaway program, so it cannot be produced on demand.
- The crate's documentation (`src/lib.rs`, "Warnings") says that operations on one entry are not reliably ordered across threads, and that a read can fail when the Credential Manager is busy.

What follows:

- A single failure of a `keyring_store` test is not evidence of a regression. Run the test again before looking for a cause in a change.
- The cause is unconfirmed. Do not add a retry to the tests or to `KeyringStore` without evidence that a retry finds the credential.
