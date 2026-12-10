# T66: Native build packages on the CI runners

## Source

- Phase document: [Phase 6](../tasks/task_phase_6.md).
- [Stack](../docs/stack.md): `cpal` needs `pkg-config` and the ALSA development files to build on Linux; `gilrs` needs `libudev-dev`.
- [Working rules](../docs/working-rules.md#automated-build): the automated build runs only when a person starts it.

## Scope

In scope:

- The Linux job of `.github/workflows/ci.yml` installs `pkg-config`, `libasound2-dev` and `libudev-dev` before it builds, without the packages that those only recommend.
- [Working rules](../docs/working-rules.md#automated-build) names the packages that a Linux build needs, so a developer's machine can be set up the same way.

Out of scope:

- The Windows job: `opus-pure` needs no CMake, and `cpal` and `gilrs` need no library on Windows.
- Starting the workflow. It costs GitHub Actions minutes, and only the owner starts it.

## Done when

- The workflow installs the packages on Linux only, in steps that each run one command, as the file's own rule says.
- The change is checked by reading; the workflow has never run, and runs when the owner starts it.
