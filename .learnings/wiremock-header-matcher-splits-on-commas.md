# `wiremock`: `header` cannot match a value that holds commas

Established: 2026-12-10, with `wiremock` 0.6.5.

`wiremock::matchers::header(name, value)` splits the header of the request on commas, trims each part, and compares the list with the one expected value. A header such as `Cache-Control: no-store, must-revalidate, no-cache` becomes three values, so `header("cache-control", "no-store, must-revalidate, no-cache")` never matches. The mock then answers HTTP 404, and the test fails far from the cause.

Use `headers(name, vec![...])` with one entry per part, in the order of the request:

```rust
headers("cache-control", vec!["no-store", "must-revalidate", "no-cache"])
```

Source: `impl Match for HeaderExactMatcher` in `wiremock-0.6.5/src/matchers.rs`. Found while testing the refresh request (T17).
