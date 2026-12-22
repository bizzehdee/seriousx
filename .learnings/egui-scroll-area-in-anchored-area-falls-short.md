# A scroll area inside an anchored egui `Area` settles short of its `max_height`

Established: 2026-12-21, measured in egui's test harness while fixing the settings window's size (#223). egui 0.38.

- The settings window in a session was an `Area` anchored at the centre, holding a `Frame` that held a `ScrollArea::vertical().max_height(0.8 × window height)`. At 1280 by 720 that cap is 576, but the drawn content ran from about 160 to 524, cut off. In a 2400-tall window it ran from about 1000 to 1550 against a cap of 1920. Ten frames gave the same result as three, so the layout had settled and was not still sizing.
- The cause inside egui is unconfirmed. The observation fits the scroll area taking its height from the `Area`'s remembered size rather than from `max_height`.
- What works: inside the `Frame`, call `ui.set_max_height(cap)`, then give the scroll area an explicit `max_height(ui.available_height() - footer)`. That sizes the rows from the space left, and the buttons drawn after it stay inside the window (`settings_screen.rs`, `session_settings.rs`).
- To check a layout like this, draw a few frames in a test at the window size and assert that a text's rectangle lies inside the window (`settings_screen::tests::texts_in_window`, `drawn_inside`). egui leaves out text that lies wholly outside the clip rectangle, so a missing text means it was cut off.
