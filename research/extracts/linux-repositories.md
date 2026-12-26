# Linux package repositories: rules, limits and toolchains

For #219, retrieved 2026-12-26. The pages are cited, not kept. The decision is in [the record](../../docs/decisions/linux-repositories.md).

## Launchpad PPA

- [Terms](https://canonical.com/legal/launchpad-terms-of-service): a PPA may hold content under a licence that is approved by the OSI, the FSF or the DFSG, among others. The terms name no rule on AI-generated code, and a search found none.
- [PPA reference](https://documentation.ubuntu.com/launchpad/user/reference/packaging/ppas/ppa): source packages only, `.deb` only, 8 GiB, no fixed limit on transfer, amd64 by default. The series is read from `debian/changelog`. Launchpad makes one signing key for each owner.
- No network while building: from other projects ([fwupd](https://github.com/fwupd/fwupd/pull/11534)), which vendor their crates.
- [One project](https://thinkutils.nrl.ai/development/packaging) reports that `dh_clean` deletes the vendored `Cargo.toml.orig` files, which breaks an offline build, and that `-X.orig` prevents it.

Rust, from Launchpad's API: `rustc-1.97` 1.97.1 is in Ubuntu 26.10, and in the updates and security pockets of 26.04 and 24.04 (universe). None has 1.98 or later.

## Fedora COPR

- [User documentation](https://docs.copr.fedorainfracloud.org/user_documentation.html): a Fedora account is needed. The licence must be on Fedora's list, and the content must follow the Fedora Project's rules, though not its packaging guidelines.
- The repositories are signed by COPR.
- A build may start from a webhook on GitHub for a new tag. A tag that is not named after the package needs the package's name in the webhook's URL.
- With the method `make srpm`, the project's own script makes the source package and may use the network.
- The build with the highest version of each package is kept. Others are deleted after 14 days. A build may take 5 hours by default.

Rust and glibc, from Fedora's package API: Rust 1.100.1 in Fedora 44, 45 and Rawhide; glibc 2.43 in Fedora 44. Fedora 44 ends on 2027-06-02 and Fedora 45 on 2027-12-08, by Bodhi.

## Fedora's policy on AI-assisted contributions

[The proposal](https://communityblog.fedoraproject.org/council-policy-proposal-policy-on-ai-assisted-contributions/) of 2025-09-25: the contributor is "fully accountable" and has to review, test and understand what they submit. A note on significant help is encouraged. [The approved policy](https://docs.fedoraproject.org/en-US/council/policies/ai-contribution-policy/) (version 1.0, 2025-10-24, read by the owner) opens with "contributing to Fedora", keeps the contributor accountable, and requires disclosure when a significant part is taken from a tool without changes. It does not name COPR.

## Debian

From Debian's archive (`madison`): Debian 13 has glibc 2.41 and Rust 1.85, with Rust 1.99 in its backports.

## GitHub Pages

[Limits](https://docs.github.com/en/pages/getting-started-with-github-pages/github-pages-limits): 1 GB for a site, a soft limit of 100 GB of transfer a month, and not for a commercial service. The two Linux packages of release 0.2.0 are 18 MB together.
