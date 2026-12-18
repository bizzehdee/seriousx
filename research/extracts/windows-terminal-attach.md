# A GUI program on Windows that writes to its terminal

For #204: `seriousx.exe` opened a terminal when started from the Start menu or Explorer. Retrieved 2026-12-18. The Microsoft pages are excerpted in `research/sources/windows-terminal-attach-2026-12-18/ms-learn-console-handles-2026-12-18.md`.

## Why the terminal opened

- MSVC's linker builds a program with `main` as a CONSOLE program unless told otherwise, and "the operating system provides a console for console applications" (`/SUBSYSTEM`). Started without a console, from Explorer or the Start menu, it gets a new one.
- rustc passes a subsystem to the linker only with `#![windows_subsystem = "..."]`. Seen on 2026-12-18 with `rustc --print link-args` for `x86_64-pc-windows-gnu`: no subsystem argument without the attribute, `-Wl,--subsystem,windows` with `#![windows_subsystem = "windows"]`.

## What a GUI program's standard handles hold

- A `/SUBSYSTEM:WINDOWS` program's standard handles "will likely be invalid on startup until AttachConsole is called", unless the parent passed handles by inheritance (`AttachConsole`, `GetStdHandle`). So a pipe or a file from the parent is there from the start; a terminal is not.
- `AttachConsole(ATTACH_PARENT_PROCESS)` attaches to the parent's console. It fails with `ERROR_INVALID_HANDLE` when the parent has none (Explorer) and `ERROR_ACCESS_DENIED` when the process already has one.
- The pages say that attaching makes the standard handles valid, but not which ones, nor whether a handle that is already set is replaced. So `seriousx-terminal-attach` sets all three itself after attaching: `CONOUT$` (opened with `GENERIC_READ | GENERIC_WRITE`, `FILE_SHARE_READ | FILE_SHARE_WRITE`, `OPEN_EXISTING`, as `CreateFileW` asks for a console that child processes may share) for output and error, the parent's own handle where it gave a file or a pipe, and null for input unless it is a file or a pipe.
- Which handles cmd and PowerShell give a GUI program they start is not in these pages; the crate does not depend on it.

## Not documented here, and unverified

- That cmd and PowerShell do not wait for a GUI program, so its output can follow their prompt and they read keys at the same time. Widely known behaviour, not checked on the target machine in this work.
