# Windows Credential Manager: a read right after a write can report "no entry"

Established: 2026-12-10, with `windows-native-keyring-store` 1.1.0 on Windows 11.

A keyring unit test fails at times because a read reports `NoEntry` directly after a successful write of the same credential. The rate was about 6 in 1,400 runs of the test binary, in groups. See bug [B1](https://github.com/bizzehdee/seriousx/issues/164) for the evidence.

What is known:

- It is not caused by tests that run in parallel. It also happened with `--test-threads=1`.
- It did not happen in 6,000 runs of the test binary on GitHub's Windows Server 2025 on 2026-12-27, neither with the code before #164 nor with the code after it. So those runs show no harm from the change, and do not show that it helps.
- It did not happen in 6,000 write-then-read cycles of a throwaway program, so it cannot be produced on demand.
- The crate's documentation (`src/lib.rs`, "Warnings") says that operations on one entry are not reliably ordered across threads, and that a read can fail when the Credential Manager is busy.
- The write is not lost. In failed runs the credential existed afterwards, although the read and the clean-up deletion directly after the write both reported "no entry". A failed run of `the_windows_credential_stays_on_the_machine` therefore leaves a test credential behind.

What follows:

- A single failure of a `keyring_store` test is not evidence of a regression. Run the test again before looking for a cause in a change.
- The cause is unconfirmed. For 2 s after a save on Windows, `KeyringStore` asks again when a read or a deletion finds nothing, and a deletion that still finds nothing is an error (#164). That a credential shows within that time is not measured: the evidence is only that it existed after the run.
- After a failed keyring test, list the credentials and delete the test ones by name. From Git Bash, `cmdkey /list` needs `MSYS_NO_PATHCONV=1`: without it Git Bash rewrites `/list` to a file path, `cmdkey` prints "The command line parameters are incorrect", and a filtered count is zero whatever is stored.
