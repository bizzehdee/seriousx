# `reqwest`: `header` appends, so set a content type before `json`

Established: 2026-12-10, with `reqwest` 0.13.5.

`RequestBuilder::header(name, value)` appends: it adds a second header when one with that name exists. `RequestBuilder::json(body)` adds `Content-Type: application/json` only when the request has no content type yet.

So the order matters for a request that names its content type itself:

- `.header(CONTENT_TYPE, ...)` and then `.json(body)`: one content type header.
- `.json(body)` and then `.header(CONTENT_TYPE, ...)`: two content type headers.

The first order is observed in `crates/signalling/tests/session_start.rs`, which counts the headers of the POST request. The second order is read from the source and was not run.

Source: `header_sensitive` and `json` in `reqwest-0.13.5/src/async_impl/request.rs`. Found while writing the session start request (T24).
