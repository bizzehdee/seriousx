# The PNG encoder for screenshots

Task [#208](https://github.com/bizzehdee/seriousx/issues/208). Checked on 2026-12-20, before the dependency was added.

## The question

A screenshot is saved as a PNG file. The workspace had no PNG encoder and no deflate implementation. The owner chose the `png` crate on 2026-12-20, subject to this check, over an uncompressed PNG or a BMP written with the standard library, which would make files of about 6 MB at 1080p.

## The crate

`png`, of the image-rs project. The client uses only its encoder: one 8-bit RGB image per file, with the sRGB chunk.

| Fact | Value | Evidence |
|---|---|---|
| Version | `0.18.1`, released 2026-02-14, pinned `=0.18.1` | crates.io API, `Cargo.lock` |
| Licence | MIT or Apache-2.0, which GPL-3.0 can take in | crates.io API |
| Repository | `image-rs/image-png`, not archived, last pushed 2026-12-10; owners on crates.io are two people and the image-rs publishing team | GitHub API, crates.io API |
| Minimum Rust | 1.73; the workspace needs 1.100 | crates.io API |
| `unsafe` | None in SeriousX | |
| Packages it adds to the lock file | Nine: `png`, `adler2` 2.0.1 (0BSD, MIT or Apache-2.0), `crc32fast` 1.5.6, `fdeflate` 0.3.7, `flate2` 1.1.11 (each MIT or Apache-2.0), `miniz_oxide` 0.8.9 and 0.9.1 (MIT, Zlib or Apache-2.0), `simd-adler32` 0.3.10 (MIT) and `zlib-rs` 0.6.10 (Zlib). `zlib-rs` is an optional backend of `flate2` that the build does not use: the lock file resolves it, `cargo tree` does not show it. `bitflags` and `cfg-if` were in the lock file already | `diff` of `Cargo.lock`, `cargo tree -i` |

## Advisories

The [OSV query](../../research/sources/osv-png-2026-12-20.json) for the nine new packages found no advisory.

## How the client uses it

The renderer gives the picture as RGBA bytes. The client drops the alpha, which is always opaque, and encodes the rest on the thread that writes the file, so encoding never runs on the draw thread.
