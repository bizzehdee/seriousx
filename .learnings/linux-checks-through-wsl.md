# Running the Linux checks through WSL from Git Bash

Established: 2026-12-10, on WSL Ubuntu 24.04 called from Git Bash on Windows.

- **Put the commands in a script file.** In `wsl.exe -d Ubuntu -- bash -lc '...'`, `$?` and `${PIPESTATUS[0]}` are expanded before the commands run: `false; echo "exit=$?"` prints `exit=0`. An exit status printed this way is worthless. A `|` inside an argument also splits the command line. A script file has neither problem.
- **Set `MSYS_NO_PATHCONV=1`** when an argument is a Linux path. Git Bash otherwise rewrites `/mnt/c/...` to `C:/Program Files/Git/mnt/c/...`.
- **Set `CARGO_TARGET_DIR` to a directory in the Linux home.** The repository is the Windows checkout at `/mnt/c/code/seriousx`. The default `target/` would mix the build output of the two systems, and the Windows drive is slow from Linux.
- **Tests of file permissions need a Linux file system.** The file store tests use the system's temporary directory, which is on the Linux file system, and they pass there. Whether the Windows drive under `/mnt/c` keeps Unix permission bits was not tested; do not put such a test there.
- **WSL has no Secret Service by default.** `KeyringStore::open()` returns `StoreError::Unavailable` there, with the D-Bus error `ServiceUnknown` for `org.freedesktop.secrets`. So the keyring tests return early on WSL, and the binary uses the file store. The Secret Service path was verified later on native Linux; see [keyring-test-passes-without-secret-service.md](keyring-test-passes-without-secret-service.md).
