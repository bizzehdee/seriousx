# Bugs

### B1: A keyring test sometimes reads "no entry" right after a successful save
- Reported: 2026-12-10
- Status: open
- Observed: On Windows, a unit test of `crates/auth/src/keyring_store.rs` fails at times: `save` succeeds, and the read that follows (`load` or `get_attributes`) reports that the credential does not exist. Seen in `the_windows_credential_stays_on_the_machine` and in `saves_loads_replaces_and_deletes`. 6 failures in about 1,400 runs of the test binary; the failures came in groups, and a later 400 runs had none.
- Expected: A read after a successful save returns the saved value.
- Reproduce: Not reproducible on demand. Run the unit tests of `seriousx-auth` filtered to `keyring_store` several hundred times.
- Diagnosis so far: Parallel tests are not the cause: 2 of 820 runs failed with `--test-threads=1`. A save followed by a read is not enough: a throwaway program did 6,000 such cycles in one process, and 600 runs of two cycles in a new process each, with no failure. Not eliminated: a busy Credential Manager (the documentation of `windows-native-keyring-store` 1.1.0 warns that a read can fail then), and other software on the machine that uses the Credential Manager. The cause is not confirmed, so no code was changed.
- Evidence added 2026-12-10: Four credentials named `seriousx-test-<process ID>-persistence` were found in Credential Manager, each from a run in which that test failed. In those runs the save reported success, the read that followed reported "no entry", the clean-up deletion also found nothing, and the credential existed afterwards. So the write is not lost: for a short time after it, a read and a deletion do not see the credential. The four were deleted by name. This fits the "busy Credential Manager" candidate and does not confirm what makes it busy.
- Effect on the product, if the same happens there: a read directly after a save could find nothing, and a sign-out directly after a sign-in could leave the credential stored while reporting success. The product does neither today: `sign-in` saves and ends, and a later run reads. Not observed in the product; the owner's two runs on 2026-12-10 worked.
