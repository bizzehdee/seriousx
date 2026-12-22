# Pictures of the UI need several frames, and time between them

Learned: 2026-12-22 (#221), egui 0.38.

Drawing an egui screen once off screen gives a wrong picture:

- An `Area` takes its size from the frame before, and fades in over time. After a few quick frames, a panel over the video is still half transparent, which looks like a wrong colour.
- One Tab is taken in each frame. Several Tab presses given in one frame move the focus once.
- A widget in a column of `Ui::columns` is stretched to the column's width, and a stretched button puts its text at the left. Put it in `ui.horizontal`.
- `ui.horizontal` takes the height of its row from `interact_size.y` of the `Ui` it is called on. Set it before the call, not in the closure.

`crates/app/src/interface_pictures.rs` allows for the first two.
