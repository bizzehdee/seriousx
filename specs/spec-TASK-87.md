# T87: Windows runs of the M1 to M7 acceptance tests

## Source

- Phase document: [Phase 9](../tasks/task_phase_9.md). The phase is done when the results of M1 to M7 are the same on Windows as on Linux.
- The acceptance tests are the "Done when" conditions of phases 2 to 8 (M1 to M7), and their acceptance tasks T21, T31, T46, T64, T71, T77, T115 and T84.

## Scope

In scope:

- One series of runs by the owner on the Windows target machine, with the debug build of the workspace at the commit of this spec, from `target\debug\seriousx.exe`. Each run, in order:
  1. M1: `sign-in` twice. The second run obtains valid tokens with no user action.
  2. M2: `consoles` lists the owner's console; `session` reports a ready session.
  3. M3: `record --output target\probe\t87.h264 --seconds 30`; the file plays in VLC and shows the console screen.
  4. M4: `play --decoder=test-pattern` shows the moving pattern; `play --verbose`, with standard error written to `target\probe\t87-play.log`, shows live video; F3 hides and shows the overlay, which shows the delay per stage.
  5. M5: in the same session, sound plays in sync with the video for 10 minutes.
  6. M6: in a session, the dashboard and a game with a controller, rumble, and the guide through View and Menu; the dashboard with keyboard and mouse; the input device changed in the settings window.
  7. M7: `seriousx` with no command: sign out, then sign in, choose the console, start a session, end it from the window, all in the window; F11 switches between windowed and full screen; an option changed in the settings window holds after a restart; the window title names the running game; a recording made from the stream view.
- By the agent, after step 3: the ignored recorded-stream test on `target\probe\t87.h264`, which also covers what T85 left unverified.
- A new record `docs/decisions/m8-windows-acceptance.md`: for each step, the owner's report, the Linux result it is compared with, and the difference, if any.
- Each difference recorded as a bug in `tasks/bugs.md` or as a new task in the phase that owns it. A fix is not part of this task.

Out of scope:

- The report of the delay per stage on Windows, which is T95. The owner may read the overlay during step 4 for it.
- T84, the Linux acceptance run of M7. Where M7 has no Linux result yet, the record says so.
- Committing the recording, the log, or any value from them that identifies the console, the account or the network.

## Units of work

1. **Runs.** The agent builds the workspace and gives the owner the steps above. The owner runs them and reports each result. Done when each step has a report, or the owner has said it was skipped.
2. **Record.** Run the recorded-stream test on the recording. Write the record, record each difference as a bug or task, and update the phase document. Done when the record covers each step and each difference has an entry.

## Done when

- Each of the seven steps has a result on Windows, reported by the owner and recorded.
- Each difference from Linux is a bug in `tasks/bugs.md` or a task in a phase document.
- No recording, log or console-identifying value is in the repository.
