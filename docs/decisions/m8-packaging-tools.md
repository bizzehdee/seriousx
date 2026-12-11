# M8: Packaging tools

Researched on 2026-12-11 by the code agent, for T88 in [Phase 9](https://github.com/bizzehdee/seriousx/milestone/9). The owner chose each tool the same day. The sources are archived in `research/sources/t88-packaging-2026-12-11/` ([index](../../research/index.md)).

Each package carries the binary `seriousx`, `LICENSE` and `NOTICE` ([Packages](../features.md#packages)).

## Choices

| Format | Task | Tool | Version | Licence | New to the build |
|---|---|---|---|---|---|
| Windows zip | T89 | PowerShell `Compress-Archive` | Built into Windows | Part of Windows | No |
| Windows MSI | T90 | WiX Toolset, `wix build` with an own `.wxs` file | 7.0.1 (2026-10-26) | MS-RL; binary releases under the Open Source Maintenance Fee agreement | Yes: installed with `dotnet tool install` at the pinned version |
| Linux `tar.gz` | T91 | GNU `tar` with `gzip` | Of the runner | GPL-3.0, not shipped | No |
| Linux deb | T92 | `cargo-deb` | 3.8.0 (2026-09-01) | MIT | Yes: `cargo install --locked --version 3.8.0` |
| Linux rpm | T93 | `cargo-generate-rpm` | 0.21.1 (2026-10-17) | MIT | Yes: `cargo install --locked --version 0.21.1` |
| Linux Flatpak | T94, T137, T138 | `flatpak-builder`, building from source as Flathub does; published on Flathub as `com.bizzeh.seriousx` | 1.4.12 (2026-09-15); runtime `org.freedesktop.Platform` 26.08 (26.08.6, 2026-12-02) | LGPL-2.1 for the tool, not shipped; MIT for the runtime's build recipes | Yes: the runner's `flatpak-builder` package and the runtime from Flathub |

None of the tools is shipped inside a package: each only builds one. The WiX Toolset's custom actions are not used, so no WiX code goes into the MSI.

## Why

- **Zip and `tar.gz`.** The runners already have the tools; nothing is added.
- **MSI: WiX 7 directly.** The released `cargo-wix` (0.3.9, 2025-03-13) supports only the "Legacy" WiX 3.14, which its developers no longer support; WiX 4 and later are supported only on its unreleased main branch. `cargo-packager` (0.11.8) downloads WiX 3.11 at build time (`WIX_URL` in `crates/packager/src/package/wix/mod.rs`). WiX 3's repository is archived. WiX 7 needs an own `.wxs` file, which T90 writes.
- **WiX's maintenance fee.** The source is under MS-RL. The binary releases come with the "Open Source Maintenance Fee Agreement" (`OSMFEULA.txt`): the fee applies only to users who use WiX in revenue-generating activities with an annual gross revenue of US$10,000 or more, and the agreement does not limit self-compiled binaries. The owner chose WiX 7 knowing this.
- **deb and rpm.** `cargo-deb` and `cargo-generate-rpm` read the package's details from `Cargo.toml` and need no packaging system of their own: `cargo-generate-rpm` builds the rpm without `rpmbuild`, so it runs on the Ubuntu runner.
- **Flatpak: built from source, for Flathub.** The owner first chose to package the binary that the runner builds, then, on asking for the Flatpak to be on Flathub, chose the source build that Flathub requires. Flathub's `org.freedesktop.Sdk.Extension.rust-stable` for 26.08 ships Rust 1.98.0 (`branch/26.08`), and the workspace needs Rust 1.100, so the Flatpak waits until the extension reaches it. Every crate is vendored with `flatpak-cargo-generator` (from `flatpak-builder-tools`), as a Flathub build has no network.

## What T89 to T94 must do

- **All.** Pin each tool's version in the build. Put the version of the workspace in each package's name. The release workflow (T136) sets that version from the tag `release/X.Y.Z` and attaches every package but the Flatpak to the GitHub release.
- **T90 (MSI).** Install WiX 7.0.1 as a dotnet tool. Write the `.wxs`: a per-machine install under Program Files, a Start menu shortcut, `LICENSE` and `NOTICE` installed beside the binary, and an upgrade code that stays the same across versions so that a new MSI replaces an old one.
- **T92 and T93 (deb, rpm).** Declare the run-time libraries: the ALSA library (`libasound2` on Debian, `alsa-lib` on Fedora) and the udev library (`libudev1`, `systemd-libs`). A Vulkan driver and a Secret Service (for the stored sign-in, R11) are needed but come from the system; list them as recommended, not required. The binary links the glibc of the runner (`ubuntu-26.04`): the packages run only on systems with that glibc or newer. T93 must record which Fedora releases that allows.
- **T94 (Flatpak).** A source manifest for `com.bizzeh.seriousx`, with the crates vendored, an AppStream metainfo file, a desktop file and an icon; Flathub's requirements for these are to be read from its current documentation. The binary is built in the SDK, so the runner's glibc does not matter. The manifest needs these permissions, each to be checked in T94's run: the GPU (`--device=dri`), sound (`--socket=pulseaudio`; `cpal` uses ALSA, which the runtime sends to PulseAudio), the network (`--share=network`), the display (`--socket=wayland`, `--socket=fallback-x11`), controllers (`--device=input` on Flatpak 1.15.6 and later, or `--device=all`), and the Secret Service (`--talk-name=org.freedesktop.secrets`). The folder chooser and links already go through the desktop portal. Whether `gilrs` sees a controller plugged in after the start, inside the sandbox, is unverified.

## Not verified

- Any tool run: T89 to T94 build the packages.
- The glibc version of the runner, for the deb and rpm packages.
- Flathub's submission rules, from memory until T94 reads them: a source build, a reviewed first submission, and updates by pull request to the app's Flathub repository.
- The permissions above: they are from the Flatpak documentation's general use, not from a run of this client.
