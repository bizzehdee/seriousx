# T130: Decision record for software rendering

## Spec

[spec-TASK-130](../specs/spec-TASK-130.md)

## Work carried out

1. **Record.** Read `force_fallback_adapter` in `wgpu-types` 30.0.2; listed the adapters of the Windows target machine with a throwaway test in `crates/pipeline/tests/`, removed after it ran: the fallback adapter is Microsoft Basic Render Driver on DirectX 12, device type `Cpu`. Wrote `docs/decisions/m9-software-rendering.md`.
2. **Owner's decision.** On 2026-12-11 the owner chose that forced software rendering also needs a decoder that gives pictures in memory.

## Deviations from the spec

None.

## Verification

- The probe's output, quoted in the record.

## Not verified

- llvmpipe through `wgpu` on Linux, and the speed of either adapter.

## Follow-up

- T131.
