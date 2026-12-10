# T121: Loading screen

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): from the moment the window opens until the first picture of the console, the window shows the app's logo, the name "SeriousX", "Loading" and a spinner, in place of a blank window. No logo exists yet; the owner provides or approves one. The stage of T118 may show beneath it.
- Features served: [User interface](../docs/features.md#user-interface).
- Open question in the phase document: the app's logo.

## Scope

In scope:

- The logo: concepts proposed to the owner, the one the owner approves kept as an SVG reference in the repository, and the same shapes drawn in the window.
- The loading screen.

Out of scope:

- The window and desktop icons (packaging).
- The stages of a session start (T118).

## Decisions

- The logo is built only from shapes that `egui` 0.38 draws (circles, rounded rectangles, polygons, strokes and Bézier curves), so that the window draws it with no new package: the client has no image decoder, and an SVG renderer would add packages. Decided here, by the agent; the owner can ask for an image instead.
- The concepts avoid the look of Xbox's mark, a sphere with an X, and Xbox green: the client must not look like Microsoft's product.
- The owner's choices, 2026-12-10: the logo is a circle, red on the left half and green on the right, with "SX" in white in the middle (option A of three splits that the agent drew). The loading screen shows in the UI in place of "Checking the stored sign-in" at start-up and of "Starting a session on <name>" until the first picture, with the console's name in small type beneath "Loading"; and in `seriousx play` from the moment the window opens until the first picture.
- The letters are drawn as strokes, not typed: the window has only the system's monospace font, which differs from machine to machine. The green is not Xbox's.

## Units of work

1. **Logo.** Three concepts as SVG files and a preview page in a git-ignored folder under `target/`, each at large and small size, on dark and light, and in a mock of the loading screen. The owner chooses one, or asks for changes. The chosen SVG goes to `docs/design/logo.svg`, with a note of its shapes and colours. Done when the owner approves a logo.
2. **Screen.** `crates/app/src/logo.rs` draws the logo from the shapes of `docs/design/logo.md`, scaled to a square; tests check the scaled points against the table. `crates/app/src/loading.rs` draws the loading screen: the logo, "SeriousX", "Loading" with `egui`'s spinner, and an optional line beneath. The spinner moves only when the window is redrawn, so: the screens' loop redraws about 30 times a second while the start-up check runs; `play` redraws while it checks the stored sign-in; and `FrameSink` gains a method `waiting`, with a default that does nothing, which `run_live` calls about 30 times a second until the sink says it has shown a picture. The screen of a session started from the UI shows the console's name beneath "Loading"; `play` shows none, since it learns the console inside the session. Done when the workspace checks pass.
3. **Documents and owner check.** `docs/features.md` with a revision row; `plan.md`'s index names `docs/design/logo.md`, if the index lists documents; the open question closed in the phase document. The owner, on Linux: `seriousx` shows the loading screen with a moving spinner at start-up and while a session starts, with the console's name, until the video; `seriousx play` shows it from the moment the window opens until the video.

## Done when

- The owner approves the logo and reports the check of unit 3.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- T121 is ticked.
