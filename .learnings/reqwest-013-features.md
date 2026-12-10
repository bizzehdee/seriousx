# `reqwest` 0.13: TLS, JSON and form support are separate features

Established: 2026-12-10, with `reqwest` 0.13.5.

The workspace pins `reqwest` with `default-features = false`, so that it does not pull in the platform TLS library, and names what it uses:

- `rustls`: TLS through `rustls`, with the `aws-lc-rs` crypto provider and the operating system's certificate store. Earlier releases named the feature `rustls-tls`.
- `json`: `RequestBuilder::json`.
- `form`: `RequestBuilder::form`. `cargo info reqwest` lists it as a feature of its own, outside the defaults.

The default features of 0.13.5 are `default-tls`, `charset`, `http2` and `system-proxy`. From the feature name, a client built without `system-proxy` does not read the system proxy settings. This was not tested.

Observed: the workspace builds on Windows (MSVC) with these features, with no extra tool installed by hand.

The build on Linux was verified on 2026-12-10 on WSL Ubuntu 24.04 with `build-essential` (GCC 13.3) and CMake 3.28 installed. `aws-lc-rs` compiles C code, so the build machine needs a C compiler. Whether the build works without CMake was not tested.
