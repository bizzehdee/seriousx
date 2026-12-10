# T1: Cargo workspace with eleven empty crate shells

## Source

- Phase document: [Phase 1](../tasks/task_phase_1.md).
- Features served: none. The task creates the layout in [Architecture](../docs/architecture.md#workspace-layout) that every feature is built in.

## Scope

In scope:

- The workspace manifest, `Cargo.lock`, `.gitignore` and `.gitattributes` at the repository root.
- The eleven crates under `crates/`, each with a manifest and one source file that holds only a crate-level documentation comment (and an empty `main` function for `app`).
- The `NOTICE` file.

Out of scope:

- Every third-party dependency.
- Every dependency between workspace crates, and every Cargo feature. Each is added by the task that first uses it.
- Every type, trait and function other than the empty `main`.
- The automated build (T2) and `docs/decisions/` (T3).
- A `rust-toolchain.toml` file. A pinned toolchain file makes `rustup` download a second toolchain on the owner's machine, which needs the owner's approval.

## Units of work

1. **Repository files.** Add `.gitignore` with the single entry `/target/`. Add `.gitattributes` with `* text=auto` and `*.sh text eol=lf`. Proof: after unit 3 builds, `git status --short` lists no path under `target/`. Done when both files exist and that check passes.

2. **Workspace manifest.** Add `Cargo.toml` with `[workspace]` (`resolver = "3"`, `members = ["crates/*"]`), `[workspace.package]` (`version = "0.1.0"`, `edition = "2024"`, `rust-version = "1.100"`, `license-file = "LICENSE"`, `publish = false`) and `[workspace.lints.rust]` (`unsafe_code = "forbid"`). The licence is declared by file because the SPDX expression is an open question in [plan.md](../plan.md#open-questions). Proof and Done when: covered by unit 3, because a workspace with no member does not build.

3. **Crate shells.** Add the crates below. Every manifest inherits `version`, `edition`, `rust-version`, `license-file` and `publish` from the workspace and has a one-sentence `description`. Every crate that is not a backend crate also has `[lints] workspace = true`, which enforces dependency rule 5 (no unsafe code outside backend crates). The three backend crates do not inherit the lint. Each library has `src/lib.rs` with a crate-level documentation comment only. `app` has `src/main.rs` with a crate-level documentation comment and an empty `main` function, and declares the binary name `seriousx`.

   | Directory | Package | Kind | Backend crate |
   |---|---|---|---|
   | `crates/core` | `seriousx-core` | library | no |
   | `crates/auth` | `seriousx-auth` | library | no |
   | `crates/signalling` | `seriousx-signalling` | library | no |
   | `crates/transport` | `seriousx-transport` | library | no |
   | `crates/input` | `seriousx-input` | library | no |
   | `crates/audio` | `seriousx-audio` | library | no |
   | `crates/pipeline` | `seriousx-pipeline` | library | no |
   | `crates/decoder-gpu-video` | `seriousx-decoder-gpu-video` | library | yes |
   | `crates/decoder-test-pattern` | `seriousx-decoder-test-pattern` | library | yes |
   | `crates/renderer-wgpu` | `seriousx-renderer-wgpu` | library | yes |
   | `crates/app` | `seriousx-app` | binary `seriousx` | no |

   Proof: `cargo metadata --no-deps --format-version 1` lists exactly these eleven package names. `cargo build --workspace --all-targets` creates `Cargo.lock` and exits 0. Done when both hold.

4. **NOTICE.** Add `NOTICE` at the repository root. It states that the file lists logic ported from open-source projects, names the three fields each entry holds (project name, licence, source file), and states that no logic has been ported yet. Done when the file exists with that content.

## Done when

On the Windows development machine, each of these commands exits 0:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo build --workspace --all-targets --locked`
- `cargo test --workspace --locked`

The same four commands on Linux are proved by T2, not by this task.
