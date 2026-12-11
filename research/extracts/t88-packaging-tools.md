# Packaging tools: facts for T88

Retrieved 2026-12-11. Files in `research/sources/t88-packaging-2026-12-11/`.

| Tool | Fact | Source file |
|---|---|---|
| `cargo-deb` | 3.8.0, 2026-09-01, MIT, repository kornelski/cargo-deb | `crates-io-cargo-deb.json` |
| `cargo-generate-rpm` | 0.21.1, 2026-10-17, MIT | `crates-io-cargo-generate-rpm.json` |
| `cargo-wix` | 0.3.9, 2025-03-13, MIT/Apache-2.0. The 0.3.9 README names WiX v3 only; the main branch's README (2026) adds "Modern" WiX v4+ and says the Legacy WiX v3 is no longer supported by its developers. | `crates-io-cargo-wix.json`, `cargo-wix-README-tag-0.3.9.md`, `cargo-wix-README-main-2026-07-17.md` (main branch) |
| `cargo-packager` | 0.11.8, 2025-11-27, Apache-2.0 OR MIT; `WIX_URL` downloads `wix311-binaries.zip` | `crates-io-cargo-packager.json`, `cargo-packager-wix-mod-main-2026-12-11.rs.txt` (main branch) |
| WiX Toolset | v7.0.1, 2026-10-26; MS-RL; binaries under the Open Source Maintenance Fee agreement (fee only for revenue-generating users with US$10,000 or more a year); `wixtoolset/wix3` is archived | `gh-wixtoolset-wix-latest-release.json`, `wix-LICENSE-v7.0.1.txt`, `wix-OSMFEULA-v7.0.1.txt`, `wix-README-v7.0.1.md` |
| `flatpak-builder` | 1.4.12, 2026-09-15, LGPL-2.1 | `gh-flatpak-flatpak-builder-latest-release.json` |
| freedesktop SDK | 26.08.6, 2026-12-02; licence MIT | `freedesktop-sdk-releases-2026-12-11.json` |
| Rust SDK extension | `branch/26.08` of `flathub/org.freedesktop.Sdk.Extension.rust-stable` ships `rust-1.98.0` | `flathub-rust-stable-26.08-manifest.json` |
| Flatpak | 1.18.6, 2026-11-24, LGPL-2.1 | not archived: read with `gh api` |
