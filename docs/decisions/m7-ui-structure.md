# M7: How the UI is put together

Phase 8 ([tasks](https://github.com/bizzehdee/seriousx/milestone/8)). The owner's decisions of 2026-12-10, before the first task of the phase.

## Starting the UI

`seriousx` with no subcommand opens the UI window, so a user who starts the program without the command line, or double-clicks it, gets the UI. Help stays on `seriousx --help`. Every subcommand works as before.

## One window

One window shows the screens in turn: sign-in, the console picker, loading, the stream, and the picker again when a session ends. The settings window (T111) is the only other window, or a panel in the same window; T111 decides.

## Which thread draws

Today the window thread handles `winit`'s events, and a stream thread, started for a session, owns the window's GPU surface and draws the video and the overlay. The owner chose that this draw thread starts when the window opens and draws every screen with `egui`. The window thread turns `winit`'s events into `egui` input with `egui-winit` and sends them to the draw thread.

Considered and not chosen:

- The window thread draws everything, and the decoder sends it each frame. The usual shape of an `egui` program, but the video would cross threads, and the delays measured in T63 and T64 would have to be measured again.
- The window thread draws the screens before a session, and hands the surface to the stream thread for a session and takes it back after. Two painters, and a handover at each start and end.

What the choice gives: the video's path does not change, so the delays of the [delay record](m4-delay-per-stage.md) hold. What it costs: input to a screen crosses a thread, so a screen sees it up to one frame later. The overlay's `egui` painter grows into one that paints any `egui` output.

## How the UI reaches the renderer

The renderer draws the picture, or black when there is none, and then hands the frame's `wgpu` encoder and target to a painter that `app` supplies, which paints over it. `app` owns the `egui` context, the screens and the `egui-wgpu` painter, and the delay overlay becomes part of its UI. `core` names only `wgpu` types for this, which dependency rule 1 already allows, so `core` stays free of `egui` and a future renderer need not know `egui`.

Considered and not chosen: widening rule 1 so that `core` names `egui`'s output, which `app` would hand to the renderer to paint. Every renderer would then have to paint `egui`.

## `egui-winit`

The owner approved `egui-winit` 0.38.0, pinned, with its default features off, as the [M4 desk check](m4-decode-render-desk-check.md#versions-that-work-together) assessed it. Without its clipboard feature, the sign-in code can be read and typed but not copied.

## Order of the tasks

The flow first: T78 start-up, T79 sign-in, T80 console picker, T81 stream view, T82 sign-out, T83 the name in the title. Then T121 loading screen, T118 session progress, T117 recording, T110 window modes, T113 and T114 the title of the running game, and T111, T112, T119 and T120 the settings. T84, the acceptance run, comes last.
