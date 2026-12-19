# Flathub's requirements for a submission

For #137, retrieved 2026-12-18. The source is Flathub's documentation for app authors, in the repository `flathub-infra/documentation` at commit `799c932a7aeeab135782dc19264457f80c41d4d9` (2026-12-17), under `docs/02-for-app-authors/`. That repository has no licence, so its pages are cited here, not kept, as the owner decided on 2026-12-19. The pages read are:

- `02-requirements.md`
- `03-metainfo-guidelines/index.md` and `03-metainfo-guidelines/01-quality-guidelines.md`
- `05-submission.md`
- `06-maintenance.md`
- `10-verification.md`
- `12-linter.md`

Quotations are short and exact. The rest is our summary. The owner put Flathub on the back burner on 2026-12-19, in favour of a PPA and an RPM repository.

## Generative AI policy

From `02-requirements.md`, "Generative AI policy":

- Submitters "must disclose any AI-generated code, documentation, packaging, or other material" in the application or its Flathub packaging, naming the affected parts and their approximate extent.
- "Flathub manifests must not contain AI-generated or AI-assisted content. Disclosure does not exempt manifests from this restriction."
- AI used only for research, discussion or debugging needs no disclosure when nothing it generated is included. Other disclosed AI-generated material is judged at the reviewers' discretion, and they may reject on its extent or role.
- "AI tools or agents must not open or automate Flathub submission pull requests, or generate their commit messages, descriptions, review comments, or replies." Submitters must not ask for AI-agent reviews.
- Undisclosed material or prohibited AI interactions may lead to rejection, and repeated violations to a permanent ban.

Related rules elsewhere:

- `05-submission.md` points to this policy before submitting. A pull request with "excessive AI-generated content" may be closed without review.
- `12-linter.md`: "Please do not use LLMs in any way to handle exceptions PRs." An exception can be denied permanently if one was used.
- `06-maintenance.md`, "Disabling LLM build diagnosis": Flathub's bot has a language model analyse failed build logs, unless `flathub.json` sets `"disable-llm-diagnosis": true`.

For SeriousX, whose code an AI agent writes, this means the following. The owner would write the manifest and open and run the submission pull request themselves, and the submission would disclose the AI-generated code.

## Inclusion policy

From `02-requirements.md`:

- **Development history.** Submissions "must demonstrate a meaningful history of development or existence, evidence of real-world use and a clear commitment to ongoing maintenance", with sustained commits and tagged releases. "Applications that have only existed for a very short period of time will generally not be accepted." Exceptions are case by case. SeriousX's first commit was on 2026-12-10.
- **Not accepted**, among others: console (terminal) software; non-functional submissions; applications that need a particular desktop or distribution; and "Host-dependent applications" that rely on host components or complicated post-install setup for core functionality.
- **Trust and history.** A submitter's prior conduct may be taken into account.
- **Stable releases only.** New applications go to the stable repository first. Nightly builds and development snapshots are not allowed.
- **English localisation** is required, and machine-generated translations cannot be used.

## Application ID and verification

From `02-requirements.md`, "Application ID", and `10-verification.md`:

- The ID is reverse DNS, with 3 to 5 components, and must match the MetaInfo file's ID. SeriousX uses `com.bizzeh.seriousx`.
- The ID's domain, here `bizzeh.com`, must be related to the project and under the author's control, and reachable over HTTPS.
- Verification is by a token at `https://<domain>/.well-known/org.flathub.VerifiedApps.txt`, or by a DNS TXT record at `_flathub.<domain>`. IDs on a code host (`io.github.<user>.<repo>`, which needs at least 4 components) are verified by signing in as the repository's owner instead.
- Whether the owner controls `bizzeh.com` is for the owner to confirm. A rename later needs a new submission.

## Building

From `02-requirements.md`:

- "There is no network access during the build process." Every dependency must be a source in the manifest with a public URL, or a local source in the pull request. A Rust application must therefore list its crates as sources. The [packaging decision record](../../docs/decisions/m8-packaging-tools.md#why) plans to vendor every crate with `flatpak-cargo-generator`.
- Everything is built from source. "Binary or precompiled files must not be present in the submission pull request." The submission holds no source code or build output either.
- Patches are allowed only when necessary, and must be included with the manifest.

## Name, icon and metadata

From `02-requirements.md`, "Name and Icon", and the MetaInfo guidelines:

- The name and icon "must be distinct and must not violate any trademarks", and "Official affiliation must not be implied by using a vendor's name in the application name or icon". The examples given are a WhatsApp client and a Firefox fork, neither of which may use the vendor's name. "SeriousX" and its logo use no vendor's name or artwork. How the description may name the console it streams from is not covered by these pages.
- A MetaInfo file that passes validation is required. The quality guidelines, which aren't required for acceptance, ask for at least one screenshot of the window alone, a short non-technical summary, and release notes for each release.

## Submitting and maintaining

From `05-submission.md` and `06-maintenance.md`:

- The submitter builds and lints the manifest locally with `org.flatpak.Builder` (`flathub-build` and `flatpak-builder-lint`), then opens a pull request against the `new-pr` branch of `flathub/flathub`, titled "Add <app ID>". A reviewer starts a test build with "bot, build".
- On approval, Flathub creates a repository for the app and invites the submitter, who must have two-factor authentication on GitHub. Updates go through that repository, not a new submission.
- Maintainers are expected to keep to the policies in force when the app was accepted. An unmaintained app may be marked end-of-life.
