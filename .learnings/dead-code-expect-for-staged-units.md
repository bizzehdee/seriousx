# Code committed before its first caller needs `expect(dead_code)`, scoped to non-test builds

Established: 2026-12-20, while committing #212 in units whose first caller came in a later unit.

- `cargo clippy -- -D warnings` fails on code that nothing outside tests calls. The lint also flags every item reachable only from dead code, one error each, so marking one function does not quiet its helpers.
- One attribute on the module covers all of it: `#[cfg_attr(not(test), expect(dead_code, reason = "… from unit N"))] mod name;` in `lib.rs`. For a few items inside a used module, put them in a nested `mod` with the same attribute (as `title_hub::art` was until unit 5).
- `expect`, not `allow`: once the later unit calls the code, the expectation is unfulfilled and the build fails, so the mark cannot be forgotten.
- Scope it with `cfg_attr(not(test), …)` when tests use the code. In the test build it is not dead, and a plain `expect` fails there as unfulfilled. An item that only the later unit uses, and no test, takes a plain `expect`.
