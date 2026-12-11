# B20: The log says no FFmpeg was found when one was found but cannot be loaded

## Spec

[spec-BUG-20](../specs/spec-BUG-20.md)

## Work carried out

1. **Loader.** `crates/decoder-ffmpeg/src/library.rs`: on Windows, `open_from` tries every absolute folder of `PATH` that holds both files, in order, and takes the first pair that loads. `open` now tells "not there" from "there but unusable". `load` reports the reason of the newest version that was found but could not be used, as a warning, in place of "no FFmpeg 4.4 to 9.1 libraries were found".
2. **Architecture.** As the owner asked during the work, before loading each library the client reads the machine field of its header. A 32-bit FFmpeg for the 64-bit client is refused with: "it is a 32-bit build, and SeriousX is 64-bit x86: install a 64-bit FFmpeg shared build ("win64" and "shared" in its name) and put its bin folder on PATH". Another mismatch names both processors.
3. **Docs.** `docs/features.md` and T128's record say so.

## Deviations from the spec

- The architecture check was not in the spec; the owner asked for it while the fix was being made.
- The log line for an FFmpeg that was found but cannot be used is now a warning, not information, so that it is seen at the default level.

## Verification

- New unit tests on Windows: files that are not libraries give the loader's error without the folder; a 32-bit header gives the refusal that names what to install; the test binary's own header matches the client's machine; folders without the files give nothing.
- Windows: fmt, clippy, build and tests passed (621 tests). WSL: the same passed (645 tests; the new tests are Windows only).
- Not checked against a real 32-bit FFmpeg: the owner had replaced it with a 64-bit build by then. The earlier probe showed that build's header as `014C`, the value the test uses.

## Not verified

- The message as the user sees it in the log of a real run.

## Follow-up

None.
