# Logo

The SeriousX logo, chosen by the owner on 2026-12-10 for the loading screen (T121): a circle, red on the left half and green on the right half, with "SX" in white across the middle. The reference is [logo.svg](logo.svg), on a 256 by 256 grid.

The window draws the logo from the same shapes with `egui`, so the SVG and the code must agree:

| Part | Shape, on the 256 grid | Colour |
|---|---|---|
| Left half | The left half of a circle at (128, 128), radius 120 | Red `#D7263D` |
| Right half | The right half of the same circle | Green `#1FA64A` |
| S | One stroke of three cubic Bézier curves: from (113, 92) through (105, 80), (70, 79) to (68, 102); through (66, 124), (114, 120) to (114, 146); through (114, 172), (76, 176) to (66, 162) | White `#FFFFFF` |
| X | Two strokes, from (142, 84) to (190, 172) and from (190, 84) to (142, 172) | White |

The strokes are 17 wide with round ends and joins. The letters are drawn as shapes, not typed, so that they look the same with any font.

The green is not Xbox's (`#107C10`): the client must not look like Microsoft's product.

The same shapes make the program's icon (B28): `crates/app/src/app_icon.rs` holds them, `egui` draws the loading screen's logo from them, and the same file draws them into pixels for the Windows program's icon resource and the X11 window's icon. The Linux packages install `logo.svg` itself as the icon `com.bizzeh.seriousx`.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-11 | Changed | The logo is also the program's icon, drawn from the same shapes (B28). |
| 2026-12-10 | Added | The logo the owner chose: option A of three splits (T121). |
