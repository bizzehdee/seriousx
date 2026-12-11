# M8: Windows runs of the M1 to M7 acceptance tests

Run by the owner on 2026-12-11 on the Windows target machine, with the debug build of the workspace from `target\debug\seriousx.exe`, for T87 in [Phase 9](https://github.com/bizzehdee/seriousx/milestone/9). The build changed during the runs, as bugs B14, B15 and B16 were fixed: the runs used builds from `ac3cff2` to `6fd3aa7`. This file holds no console name, server ID, address or token.

## Results

| Milestone | Check | Windows, 2026-12-11 | Linux |
|---|---|---|---|
| M1 | Sign-in, and a second run with no user action; sign-out | Works, as the owner reported. | Used in the Linux runs of 2026-12-10; not run there as an acceptance test. |
| M2 | The console list; a ready session | Works. | Used in the Linux runs; not run there as an acceptance test. |
| M3 | `record` writes a file that shows the console | Works: the file plays in VLC. | Recorded with `record` for T63. |
| M4 | The test pattern; live video; F3 hides and shows the overlay | Works. The delay readings were not taken (T95). | Works ([T64](https://github.com/bizzehdee/seriousx/issues/64)). |
| M5 | Sound in sync with the video | In sync, as the owner reported. The 10-minute run on Windows is [T71](https://github.com/bizzehdee/seriousx/issues/71). | Sound plays. |
| M6 | Controller on the dashboard and in a game; rumble | Works. | Works ([T77](https://github.com/bizzehdee/seriousx/issues/77)). |
| M6 | The guide button | Windows takes the press for the Xbox Game Bar ([B2](https://github.com/bizzehdee/seriousx/issues/165)); View and Menu together open the guide. | The press does not reach the client ([B4](https://github.com/bizzehdee/seriousx/issues/167)); View and Menu together open the guide. |
| M6 | Keyboard and mouse; the input device changed in the settings | Works, in the owner's "all checks look good". | Works ([T115](https://github.com/bizzehdee/seriousx/issues/115)). |
| M7 | Sign out, sign in, a session started and ended, all in the window | Works. | Seen by the owner in T78 to T82. T84, the acceptance run, is open. |
| M7 | F11; a setting kept after a restart; the title of the running game; a recording from the stream view | Works: F11 switches modes, the title follows the game, the recording plays with sound in VLC at the full resolution, and the setting is in the owner's "all checks look good". | Seen by the owner in T110, T111, T114 and T117. |

## Differences from Linux

- **The window is white for about a second at its start**, on Windows only: [B17](https://github.com/bizzehdee/seriousx/issues/180), fixed by showing the window with its first frame.
- **The guide button**: a different cause on each system, the same result and the same workaround. Not a new difference.

## Bugs found during the runs that are not Windows-only

- [B13](https://github.com/bizzehdee/seriousx/issues/176): a second client on the same console takes the console; closed, not a fault of the client.
- [B14](https://github.com/bizzehdee/seriousx/issues/177): reconnect never gave up; fixed.
- [B15](https://github.com/bizzehdee/seriousx/issues/178): no sound once after a reconnect; open, not reproduced, with log lines added.
- [B16](https://github.com/bizzehdee/seriousx/issues/179): the window's screens were slow to react; fixed and checked by the owner.

## Not verified

- The recorded-stream test on a recording made on 2026-12-11: the owner deleted the recording after playing it. T57's results stand.
- The delay per stage on Windows: T95.
- Whether B16 also showed on Linux: the cause is in shared code, so it did unless the frames there came often enough to hide it.
