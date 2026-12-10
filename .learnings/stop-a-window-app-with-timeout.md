# Stop a window program started from Git Bash with `timeout`

Established: 2026-12-10 (T59, T61).

Observed: `seriousx play` was started in the background from Git Bash, its Windows process ID read from `/proc/<pid>/winpid`, and `taskkill //PID <id> //F` run on that ID after six seconds. The window stayed open and the command that waited on it hung for ten minutes. The process had another ID in `tasklist`. Why the ID differed is not confirmed.

`timeout 6 ./target/debug/seriousx.exe play ...` stopped the program after six seconds, with exit code 124, and no `seriousx.exe` was left in `tasklist`.

So, to run a window program for a set time in a check: use `timeout <seconds> <program>`, and confirm with `tasklist //FI "IMAGENAME eq <name>"` afterwards. Stop a leftover only by an ID that the check itself started.
