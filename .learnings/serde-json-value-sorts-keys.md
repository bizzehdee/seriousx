# `serde_json`: a `Value` sorts its keys, a struct keeps its field order

Established: 2026-12-10, with `serde_json` 1.0.157 and without its `preserve_order` feature.

`json!(...)` and `serde_json::to_value(...)` build a `Value`. Its object is a sorted map, so the keys come out in alphabetical order, whatever order the source had. `serde_json::to_string(&a_struct)` writes the fields in the order of the struct.

So a JSON **text** whose key order must match a reference is written with `to_string` on a struct, not through a `Value`.

Observed while writing the ICE exchange (T38): each candidate is sent as a JSON text inside the request body. Built with `json!`, the text had `sdpMLineIndex` before `sdpMid`, and the test that compares the body with the reference's form failed. Built with `to_string` on the struct, it passed.

Whether the streaming service cares about the order is not known. A JSON parser does not. The order of the reference is kept because it is the only one known to work.

The same holds for a body that is parsed into a `Value` and written back. The redacted capture of the sign-in replies (#13, `crates/auth/src/reply_capture.rs`) does this, so its files have their keys in alphabetical order, not in the service's order. A fixture made from one does not show the service's key order; the raw captures of the streaming service do.
