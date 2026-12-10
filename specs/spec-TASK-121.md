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
- Open, for the owner: which concept, and where the loading screen shows (unit 2).

## Units of work

1. **Logo.** Three concepts as SVG files and a preview page in a git-ignored folder under `target/`, each at large and small size, on dark and light, and in a mock of the loading screen. The owner chooses one, or asks for changes. The chosen SVG goes to `docs/design/logo.svg`, with a note of its shapes and colours. Done when the owner approves a logo.
2. **Screen.** Settled with the owner after unit 1: which stretches of waiting show the loading screen, in the UI and in `seriousx play`. Then the screen's code, with the logo drawn from the same shapes, the name, "Loading" and `egui`'s spinner, and tests of any logic it has.
3. **Documents and owner check.** `docs/features.md` with a revision row; the open question closed in the phase document. The owner's check on Linux.

## Done when

- The owner approves the logo and reports the check of unit 3.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- T121 is ticked.
