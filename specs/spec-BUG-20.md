# B20: The log says no FFmpeg was found when one was found but cannot be loaded

## Source

- Bug: [B20](../tasks/bugs.md#b20-the-log-says-no-ffmpeg-was-found-when-one-was-found-but-cannot-be-loaded).
- Features served: [Backend selection](../docs/features.md).
- [Spec of T129](spec-TASK-129.md): the log says which FFmpeg was loaded, or why none was, never with a path that can hold the user's name.

## Diagnosis

Confirmed (see the bug). On Windows, `open` takes the first folder of `PATH` that holds both files and drops the loader's error.

## Fix

1. `crates/decoder-ffmpeg/src/library.rs`, Windows: try every absolute folder of `PATH` that holds both files, in order, and take the first pair that loads. When none loads but one was found, give a reason naming the `avcodec` major and the loader's error, with its cause (for error 193, "%1 is not a valid Win32 application. (os error 193)"), and no path.
2. `load` reports that reason, for the newest version that had one, in place of "no FFmpeg 4.4 to 9.1 libraries were found". Linux is unchanged: there a failed load of a soname is the usual sign that the version is not installed, and the system's error can name a library's folder.
3. Test: a folder with files of the right names that are not libraries gives the reason, which does not hold the folder's path.

## Done when

- The test passes, and the Windows and WSL checks pass.
- With the owner's earlier 32-bit FFmpeg, the reason would name error 193; that build has been replaced, so this is checked by the test only.
