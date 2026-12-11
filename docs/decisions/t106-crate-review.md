# T106: review of the added crates

Run on 2026-12-11 on Linux, at commit `243dfd4`, against the committed `Cargo.lock`. [Spec](https://github.com/bizzehdee/seriousx/issues/106).

## Method

- **Use.** For each member crate, a search of its `src`, `tests` and build files for each third-party crate that its `Cargo.toml` names, under `[dependencies]`, `[dev-dependencies]` and target tables.
- **Lock-file saving.** From `cargo metadata --locked`, the packages reachable from the workspace members, all targets included, with and without the edges from the members to one crate. The difference is what leaves `Cargo.lock` when that crate alone goes. A crate that another crate also pulls in saves nothing.
- **Own-code size.** An estimate, in lines with tests, of code that does what the workspace uses of the crate, and no more.

## Totals

- `Cargo.lock`: 556 packages, of which 11 are the workspace's crates and 545 are third-party.
- 27 third-party crates are named directly. **Every one is used**, so this review removes none.

## Every direct crate

| Crate | Used by | Use | Packages that leave with it alone | Verdict |
|---|---|---|---|---|
| `str0m` | transport | WebRTC, DTLS, SRTP, ICE | 50 | Kept: security (DTLS). |
| `zbus-secret-service-keyring-store` | auth | Linux credential store | 44 | Kept: security (credential store). |
| `reqwest` | app, auth, signalling | HTTPS with `rustls` | 28 | Kept: security (TLS). |
| `gpu-video` | decoder-gpu-video | Vulkan Video H.264 decoder | 13 | Kept: the decoder backend. |
| `cpal` | audio | Audio output | 9 | Kept: per-system audio output is not small. |
| `wiremock` | app, auth, signalling (tests only) | HTTP mock server: 65 mocks in 28 files, matching method, path, header, body text and JSON; counts; 2 reads of received requests | 8 | **Listed** (see below). |
| `gilrs` | input | Controllers on Linux and Windows | 8 | Kept here; the own controller layer is T122's decision record. |
| `clap` | app | Command line: 7 subcommands, 19 options, help, version, ranges | 6 | **Listed** (see below). |
| `tracing-subscriber` | app | One log output to standard error, filtered to the workspace's crates by level | 3 | **Listed** (see below). |
| `egui-winit` | app | egui's input from `winit` | 3 | Kept: the UI's input layer. Its `links` feature alone keeps 1 package, `webbrowser`, which opens the sign-in link; replacing it means starting a system program with a URL that the service sends, which is a security boundary, so it is not listed. |
| `arboard` | app | Copying the sign-in code to the clipboard | 3 | Kept: a clipboard on X11, Wayland and Windows is not small, and the Windows part needs unsafe code, which the app crate forbids. |
| `windows-native-keyring-store` | auth | Windows credential store | 2 | Kept: security (credential store). |
| `toml` | app | Reading `seriousx.toml` and the window-mode state file into `serde` types | 2 (1 if `toml_edit` reads instead) | **Listed** (see below). |
| `rfd` | app | The system's folder chooser | 2 | Kept: the Windows dialog needs COM and unsafe code; the Linux portal is not small. |
| `egui-wgpu` | app | egui's drawing with `wgpu` | 2 | Kept: the UI's drawing layer. |
| `opus-pure` | audio | Opus audio decoder | 1 | Kept: a codec is not small. |
| `winit`, `wgpu`, `egui`, `tokio` | several | Window, GPU, UI, async runtime | 0 | Kept: the base of the client; others pull them in too. |
| `serde`, `serde_json`, `toml_edit`, `tracing`, `thiserror` | several | Data formats, settings file edits, logging, error types | 0 | Kept: other crates pull each in too (`serde_json` by `reqwest`, `thiserror` by `wgpu`'s `naga` and others), so own code would save nothing. |
| `keyring-core` | auth | Credential store interface | 0 | Kept: security (credential store). |
| `uuid` | transport | Random session IDs (v4) | 0 | Kept: security (a secure random source); `gilrs`, `zbus` and `accesskit` pull it in too. |

## Listed for the owner's decision

| Crate | Own code | Packages that leave `Cargo.lock` | Ships in the client? | Notes |
|---|---|---|---|---|
| `toml` | About 10 lines: read with `toml_edit::de::from_str`, with `toml_edit`'s `serde` feature on. | 1 (`toml`; `serde_spanned` stays for `toml_edit`'s `serde` feature) | Yes | Smallest change. The error text of a bad file changes to `toml_edit`'s, which is the same parser. |
| `tracing-subscriber` | About 150 lines: a `tracing::Subscriber` that keeps events of `seriousx*` targets at the chosen level, formats the time (UTC), level, target, message and fields to standard error, and ignores spans, which the workspace does not create. | 3 (`tracing-subscriber`, `sharded-slab`, `thread_local`) | Yes | The filter is a privacy control: only the workspace's messages are written. Its tests move over unchanged. |
| `clap` | About 350 lines: argument parsing for 7 subcommands and 19 options, `--help` and `--version` text, range checks, and error messages; the 9 tests of the command line rewritten against it. | 6 (`clap`, `clap_builder`, `clap_derive`, `clap_lex`, `anstyle`, `heck`) | Yes | Over the 300-line guide of the spec. Help text then has to be kept up to date by hand. |
| `wiremock` | About 300 lines: a test HTTP/1.1 server on `127.0.0.1` with the five matchers used, call counts and the record of requests; then the imports of 28 test files changed. | 8 (`wiremock`, `deadpool`, `deadpool-runtime`, `futures`, `futures-executor`, `assert-json-diff`, `base64`, `num_cpus`) | No: tests only | Saves build time, not client size. |

## The owner's decision

On 2026-12-11 the owner chose to replace `toml` (T125), `tracing-subscriber` (T126) and `clap` (T127) with own code, and to keep `wiremock`.

## What this does not settle

- **Advisories.** Not checked in this review; the crates were checked when each was added.
- **Features.** Only whole crates were measured, apart from `egui-winit`'s `links`. A feature that brings packages the client does not use is not covered.
- **The estimates** are not measured: no replacement was written.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-11 | Changed | The owner's decision on the four listed crates. |
| 2026-12-11 | Created | The review of T106: every direct crate is used; four listed for the owner's decision. |
