# T2: Automated build on Linux and Windows

## Source

- Phase document: [Phase 1](../tasks/task_phase_1.md).
- Features served: none. The task enforces requirement R2 in [Constraints](../docs/constraints.md) and rule 10 in [Working rules](../docs/working-rules.md).

## Scope

In scope:

- One GitHub Actions workflow. The repository's remote is on GitHub.

Out of scope:

- Release builds, packaging and artefact upload (M8).
- Linux system packages. No crate needs one yet.
- A build cache. The workspace has no dependency to cache.
- macOS.

## Units of work

1. **Workflow file.** Add `.github/workflows/ci.yml`.
   - Triggers: a push to `main`, and every pull request.
   - Permissions: `contents: read` only.
   - One job with a matrix of two runners, `ubuntu-26.04` and `windows-2025`, with `fail-fast: false`.
   - Steps, in order: check out the repository with `actions/checkout` pinned to commit `3d3c42e5aac5ba805825da76410c181273ba90b1` (release v7.0.1) and `persist-credentials: false`; install Rust 1.100.1 with the `clippy` and `rustfmt` components through the `rustup` that the runner provides; `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo build --workspace --all-targets --locked`; `cargo test --workspace --locked`.
   - Every `run` step holds one command, so the step behaves the same in `bash` on Linux and in PowerShell on Windows.
   - The Rust version is declared one time, in a workflow-level `env` value.

   Proof: the four `cargo` commands exit 0 on the Windows development machine, and one run of the workflow on GitHub passes on both runners.

## Done when

- A run of the workflow on GitHub shows the job passing on `ubuntu-26.04` and on `windows-2025`.
