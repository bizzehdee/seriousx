# T66 summary: native build packages on the CI runners

Spec: [spec-TASK-66](../specs/spec-TASK-66.md). Change finished on 2026-12-10. The workflow has not run since, so the task is not ticked.

## What was done

- `.github/workflows/ci.yml`: on Linux only, `sudo apt-get update`, then `sudo apt-get install --yes --no-install-recommends pkg-config libasound2-dev libudev-dev`, each its own step, before the checks.
- [Working rules](../docs/working-rules.md#automated-build): the three packages and the command for Ubuntu.

## Checks

By reading only. The same packages, installed by the owner, let WSL's Ubuntu 24.04 build and test the workspace (384 tests). The runner is `ubuntu-26.04`, whose package names are not checked.

## Deviations from the spec

None.

## Not verified

- A run of the workflow. The working rules ask for one at the end of each milestone; none has run since M3, so M4 and M5 have no CI result. Only the owner starts a run.
