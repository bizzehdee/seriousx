# Phase 10: Stability (M9)

## Goal

Add reconnect, keyframe recovery and error messages, a software decoder and a software renderer that the user can force, and a choice of the highest stream resolution. Test packet loss over Wi-Fi. This phase completes [Stream recovery](../docs/features.md#stream-recovery). The owner must run the acceptance tests against the real console.

## Tasks

- [ ] T96: Reconnect: after the connection drops, the client restores the stream without a restart of the client.
- [x] T97: An option that forces a decoder error, for the recovery test. [Summary](../summaries/summary-TASK-97.md)
- [x] T98: Keyframe recovery under packet loss: when a frame cannot be assembled or decoded, the client requests a keyframe and the picture recovers. Delivered by T57, T60 and T61. [Summary](../summaries/summary-TASK-98.md)
- [x] T99: Error messages: each failure of sign-in, session start, connection and backend selection shows its reason to the user. [Summary](../summaries/summary-TASK-99.md)
- [ ] T100: Packet loss test over Wi-Fi, with the result recorded in `docs/decisions/`. Needs the owner.
- [ ] T101: Acceptance run: a 60-minute session completes, and a forced decoder error recovers without a restart. Needs the owner.
- [ ] T102: Report of the measured delay per stage. Needs the owner.
- [x] T106: Review of every third-party crate that the workspace has added: remove each crate that nothing uses, and list each crate that a small amount of own code could replace, with the size of that code and the packages that would leave the lock file. Report the list to the owner, who decides on each replacement. A crate that handles security, for example TLS, DTLS or the credential store, is not replaced by own code. [Record](../docs/decisions/t106-crate-review.md), [summary](../summaries/summary-TASK-106.md).
- [x] T125: Read `seriousx.toml` and the window-mode state file with `toml_edit`'s reader in place of `toml`, as the owner chose in T106. [Summary](../summaries/summary-TASK-125.md)
- [x] T126: An own log writer in place of `tracing-subscriber`, keeping the filter that writes only the workspace's messages, as the owner chose in T106. [Summary](../summaries/summary-TASK-126.md)
- [x] T127: An own command-line parser in place of `clap`, with the same subcommands, options, help and version text and range checks, as the owner chose in T106. [Summary](../summaries/summary-TASK-127.md)
- [x] T122: Decision record for an own controller layer in place of `gilrs`, as the owner asked: what each system offers for Xbox controllers (on Windows, Windows.Gaming.Input with trigger rumble, XInput and its undocumented call that reads the guide button, and Microsoft's GameInput; on Linux, evdev from the kernel's Xbox drivers, and hidraw for trigger rumble), what `gilrs` leaves out, the unsafe code each path needs, and the cost of keeping it. The owner decides whether to build it. [Record](../docs/decisions/m9-controller-layer.md), [summary](../summaries/summary-TASK-122.md).
- [x] T128: Decision record for the software H.264 decoder: FFmpeg's, as the owner chose, loaded at run time from the libraries of an FFmpeg the user has installed, never required to build or shipped, and offered only when found. The libraries and versions looked for, the functions and fields used and why they hold across versions, the loader (`libloading` 0.8.9, approved by the owner), the unsafe code, and the decoder's speed on a recording of the owner's console on both target machines. [Record](../docs/decisions/m9-ffmpeg-decoder.md), [summary](../summaries/summary-TASK-128.md). Measured in WSL and on Windows on the Windows target machine; the owner closed it without the Linux target machine.
- [x] T129: FFmpeg decoder backend, in its own crate, giving pictures in system memory: found at run time, a candidate of the selection only when FFmpeg's libraries load, and in the settings window's decoder list only then. Choosing it in the settings window or with `--decoder` forces software decoding, as the owner asked. Hardware decoding through FFmpeg is a later task. [Summary](../summaries/summary-TASK-129.md)
- [x] T130: Decision record for software rendering: `wgpu` on a CPU adapter (WARP through DirectX 12 on Windows, llvmpipe through Vulkan on Linux) or another renderer, what each needs on the target machines, and its delay. [Record](../docs/decisions/m9-software-rendering.md), [summary](../summaries/summary-TASK-130.md).
- [x] T131: Software renderer backend. Choosing it in the settings window's renderer option or with `--renderer` forces software rendering, as the owner asked. [Summary](../summaries/summary-TASK-131.md)
- [x] T132: Decision record for the stream resolution: whether the streaming service lets the client ask for a resolution, read from the current source of the reference projects, which values it accepts, and what the console sends for each. [Record](../docs/decisions/m9-stream-resolution.md), [summary](../summaries/summary-TASK-132.md).
- [x] T133: An option for the highest stream resolution the client accepts, in the settings window, `seriousx.toml` and the command line, if T132 finds a way. The owner asked for it. [Summary](../summaries/summary-TASK-133.md)
- [x] T134: A setting for the start of a session when the console picker opens: start on the only console when the account has one, start on the console of the last session, or never start without the user. In the settings window and `seriousx.toml`. The default keeps today's behaviour, the only console. The owner asked for it. [Summary](../summaries/summary-TASK-134.md)
- [x] T135: A notice in the window after each switch of the window mode, by its key or by the settings window, that names the mode now in use: windowed, borderless full screen or exclusive full screen. It shows for a moment over any screen and over the stream, and is not sent to the console. The owner asked for it. [Summary](../summaries/summary-TASK-135.md)
- [x] T139: Decision record for the scaling of the picture to the window: the filters that can run on the GPU in the renderer's draw (the bilinear filtering of today, bicubic, Lanczos, AMD FidelityFX Super Resolution 1 and others), the quality of each when the picture is made smaller or larger, the time each adds per frame on both target machines, and each one's licence. The owner chooses which to offer. The owner asked for it. [Record](../docs/decisions/m9-scaling-filter.md), [summary](../summaries/summary-TASK-139.md).
- [x] T140: An option for the scaling filter, in the settings window, `seriousx.toml` and the command line, with the filters the owner chose in T139: bilinear, Catmull-Rom, FSR 1 and Lanczos-3, run on the GPU in the renderer's draw so that it adds no copy and no queue. [Summary](../summaries/summary-TASK-140.md)
- [x] T141: The latency overlay (F3) also shows the stream's data rate and the size of the picture, as the owner asked. [Summary](../summaries/summary-TASK-141.md)
- [x] T142: With `--verbose`, the log gets the latency overlay's figures every few seconds, whether the overlay is shown or not, as the owner asked. [Summary](../summaries/summary-TASK-142.md)
- [x] T143: The latency overlay starts hidden, as the owner asked. [Summary](../summaries/summary-TASK-143.md)
- [x] T144: "Audio Catch Up": when the sound falls behind the picture, as after a system sound on Windows (B21), drop the late sound at once ("Drop Late Audio", the default) or play it fast for a moment ("Speed Up Audio"), in the settings window, `seriousx.toml` and the command line, as the owner asked. [Summary](../summaries/summary-TASK-144.md)
- [ ] T163: Settings in a session, as the owner asked on 2026-12-11: a Settings button on the stream bar opens the Settings window over the stream. A setting that can change live takes effect at once; one that cannot (such as the decoder, the stream resolution or the input system) is saved and marked as applying to the next session.

## Done when

- A 60-minute session completes.
- A forced decoder error recovers without a restart.
- The measured delay per stage is reported to the owner.
- Software decoding and software rendering can each be forced, and a live stream runs with each.
- The highest stream resolution can be set, or the T132 record shows that the service offers no such choice.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-11 | Added | T163: settings in a session, from the stream bar, as the owner asked. |
| 2026-12-11 | Changed | T122 is done: the controller layer record; the owner decides whether to build it. |
| 2026-12-11 | Changed | T97 is done: `--force-decoder-error`, hidden from the help. |
| 2026-12-11 | Changed | T99 is done: error messages. |
| 2026-12-11 | Changed | T144 is done: Audio Catch Up. |
| 2026-12-11 | Added | T144: Audio Catch Up, as the owner asked, from B21. |
| 2026-12-11 | Added | T142 and T143, as the owner asked: the overlay's figures in the log with `--verbose`, and a hidden start. T141 to T143 are done. |
| 2026-12-11 | Changed | T140 is done: the scaling filter option. |
| 2026-12-11 | Changed | T139 is done; T140 names the four filters the owner chose. |
| 2026-12-11 | Added | T141: the data rate and the picture size in the latency overlay, as the owner asked. |
| 2026-12-11 | Changed | T128 is done, closed by the owner on the measurements in WSL and on Windows. |
| 2026-12-11 | Changed | T129 is done: the FFmpeg decoder. T128's record exists; its speed on Windows and on the Linux target machine is still to measure. |
| 2026-12-11 | Changed | T128 and T129: FFmpeg, loaded at run time when installed and offered only then, as the owner chose. |
| 2026-12-11 | Added | T139 and T140: a better filter for scaling the picture, as the owner asked. |
| 2026-12-11 | Changed | T131 is done: the software renderer. |
| 2026-12-11 | Changed | T130 is done: `wgpu`'s software adapter, with a decoder that gives pictures in memory, as the owner chose. |
| 2026-12-11 | Changed | T133 is done: the highest stream resolution, Full or Reduced. |
| 2026-12-11 | Changed | T132 is done: the system name chooses between the console's own size and 720p; the owner chose to build T133 with both. |
| 2026-12-11 | Changed | T135 is done: the window mode notice. |
| 2026-12-11 | Changed | T134 is done: the session start setting. |
| 2026-12-11 | Changed | T127 is done: the own command-line parser. |
| 2026-12-11 | Changed | T126 is done: the own log writer. |
| 2026-12-11 | Changed | T125 is done: `toml` is gone. |
| 2026-12-11 | Changed | T98 is done: delivered by T57, T60 and T61, found in the audit of open tasks. |
| 2026-12-11 | Added | T135: a notice naming the window mode after each switch, as the owner asked. |
| 2026-12-11 | Added | T134: the setting for starting a session by itself, as the owner asked. |
| 2026-12-11 | Added | T128 to T133: a software decoder and a software renderer that the user can force, and the highest stream resolution, as the owner asked. |
| 2026-12-11 | Changed | T106 done: the owner chose to replace `toml`, `tracing-subscriber` and `clap` (T125 to T127) and to keep `wiremock`. |
| 2026-12-11 | Changed | T106: the review is recorded in [t106-crate-review](../docs/decisions/t106-crate-review.md); no crate was unused; four wait on the owner's decision. |
| 2026-12-10 | Added | T122: a decision record for an own controller layer, as the owner asked. |
| 2026-12-10 | Added | T106: review of the added crates for unused and replaceable ones, as the owner asked. |
| 2026-12-10 | Added | Tasks T96 to T102 drafted. |
| 2026-12-10 | Created | Goal and done conditions from milestone M9 of the owner's handover. |
