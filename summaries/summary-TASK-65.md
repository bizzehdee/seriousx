# T65 summary: decision record for the Opus decoder and `cpal`

Spec: [spec-TASK-65](../specs/spec-TASK-65.md). Finished on 2026-12-10.

## What was done

- [Audio desk check](../docs/decisions/m5-audio-desk-check.md): what the console sends, `opus` 0.4.0 against `opus-pure` 0.2.6, `cpal` 0.18.2 and its Linux needs, the size of the tree, advisories, the two development machines, and the owner's decision.
- The advisory query is archived and indexed. [Stack](../docs/stack.md) names `opus-pure` and `cpal`.

## Checks

A record has no test. The figures come from `cargo info`, the crates.io API, the GitHub API, OSV, and `cargo tree` in a copy of the workspace.

## Deviations from the spec

- The task names `opus`; the record also covers the pure-Rust decoders, one of which the owner chose.

## Not verified

- `opus-pure`'s conformance claims, and any decoder on the console's audio.
