# Media Foundation can be missing from Windows

Established: 2026-12-27, while building the decoder (#283).

- The editions "N" of Windows lack Media Foundation. The `windows` crate links its functions by name, and a program linked to `mfplat.dll` does not start where that file is missing. So `decoder-media-foundation` loads it at run time. The interfaces need no link.
- GitHub's image `windows-2025` does not list Media Foundation among its features. The test of the decoder writes "NOT TESTED" there and passes, so a green run does not show that it decodes. Try it on a real Windows computer.
- The crate compiles for `x86_64-pc-windows-gnu` on Linux with `cargo clippy -p seriousx-decoder-media-foundation --all-targets --target x86_64-pc-windows-gnu`, without a C compiler for Windows. The whole client does not.
