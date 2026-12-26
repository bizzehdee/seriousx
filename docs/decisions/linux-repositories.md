# Package repositories for Linux

Task [#219](https://github.com/bizzehdee/seriousx/issues/219), researched on 2026-12-26. The facts and their sources are in [the extract](../../research/extracts/linux-repositories.md). The owner has not chosen yet.

## The question

How can Linux users install SeriousX from a repository, and get updates with their system's?

## What the build allows

- The `.deb` and `.rpm` of today are built on Ubuntu 26.04 and need glibc 2.43. They install on Ubuntu 26.04 and Fedora 44 and later, and not on Ubuntu 24.04 or Debian 13. A repository of the same files has the same limit.
- The workspace asks for Rust 1.100. That is the project's own choice: no dependency asks for more than 1.95, and Clippy finds no use of a standard library item newer than 1.97. A build with 1.97 was not run.
- The vendored crates of all systems are 665 MB, and 57 MB as `tar.xz`.

## The routes

| | Launchpad PPA | Fedora COPR | Own repository on GitHub Pages |
|---|---|---|---|
| Systems | Ubuntu 24.04, 26.04, 26.10 | Fedora 44, 45 and Rawhide | Those of today's packages |
| Who builds | Launchpad, from a signed source package | COPR, from the repository's tag | The release workflow, as today |
| Rust there | 1.97 on each: `rust-version` has to go down to 1.97 | 1.100.1 | Not needed |
| Crates | Vendored into the source package | Vendored while the source package is made, where the network is allowed | Not needed |
| Who holds the key that users trust | Launchpad | COPR | This project, in a GitHub secret |
| Secret in the release workflow | None, if the owner uploads from their own computer | None: a webhook on GitHub starts the build | The signing key |
| Limits | 8 GiB | One build of each package is kept, older ones for 14 days | 1 GB of files, 100 GB of transfer a month |
| Rules | A free licence. No rule on AI-generated code was found | A licence that Fedora allows, and Fedora's rules | Not for a commercial service |
| Users type | `add-apt-repository`, then `apt install` | `dnf copr enable`, then `dnf install` | A key, a source file, then the install |

## Recommendation

The PPA and COPR, both built from source by the service.

- **Security.** A package repository can put a program on every user's computer, as root. With these two, no key that users trust is in this project's hands, so a break-in at GitHub Actions cannot sign an update. With an own repository it could.
- **Reach.** Ubuntu 24.04 is added, which today's `.deb` cannot serve.
- **Use.** One command adds each repository, and it brings the key.

The cost is two more ways to build, a lower Rust version, and one command that the owner runs for each release.

Debian stays without a repository, as a PPA is for Ubuntu. Today's `.deb` does not install on Debian 13 either, whose glibc is 2.41; the README says that it does, and has to be corrected. Its backports have Rust 1.99, so a package for it could be built, which is a task of its own.

## Not verified

- A build with Rust 1.97, and any build on Launchpad or COPR.
- That Launchpad's builders have no network: other projects say so, and its own documentation was not found to.
- The approved text of Fedora's policy on AI-assisted contributions, and whether it covers COPR. The proposal of September 2025 encourages a note where the help was significant. The page of the approved text does not let programs read it, so the owner has to.
