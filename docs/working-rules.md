# Working rules

## Rules for the code agent

1. Do not change a requirement (R1 to R11 in [Constraints](constraints.md)) without asking the owner.
2. Complete the milestones in order. Do not start UI work before M3 is done.
3. Verify each assumption (A1 to A10 in [Risks](risks.md)) when its milestone starts. Write one short file per result in [`docs/decisions/`](decisions/).
4. Read the current source of the projects in [References](references.md) for every protocol detail. Do not write an endpoint, header or packet format from memory.
5. Check the current version and API of each crate before use. Pin exact versions in `Cargo.toml`.
6. Never write a token to a log, a test fixture, a commit or an error message.
7. Stop and ask the owner when a step needs the Microsoft account, the console or a target machine.
8. List in `NOTICE` each open-source project that logic is ported from or data is taken from, once: its licence, the source files used, and where they are used. A new use of a listed project extends its entry.
    Do not store other projects' source code in the repository, `research/` included: cite the repository, the commit and the file's path, and quote only what a record needs.
9. Keep unsafe code inside backend crates. Add a comment that states why each unsafe block is correct.
10. Keep the builds for Linux and Windows passing after every milestone.
11. Report the measured delay per stage at the end of M4, M8 and M9.

## Automated build

During development the automated build runs only when a person starts it by hand. It does not run on a push or on a pull request, because GitHub Actions minutes cost money. The owner decides when this changes. The release workflow (T136) is the exception the owner asked for: it runs when a tag `release/X.Y.Z` is pushed.

A build on Linux needs two system packages, which the Linux job installs: `pkg-config` and `libasound2-dev` (ALSA, for `cpal`). On Ubuntu: `sudo apt-get install pkg-config libasound2-dev`. Windows needs none.

The Android app's APK is built by hand with `packaging/android/apk.sh`; the release workflow builds its bundle for Google Play (#279). Its comment names what it needs. The Java libraries are pinned by checksum in `packaging/android/gradle/verification-metadata.xml`; after a change of one, write the file again with `--write-verification-metadata sha256` and an empty `GRADLE_USER_HOME`, as Gradle leaves out what its cache holds (#282). Compare what is new with the official server. `packaging/android/apk.sh check` tells in a minute whether Gradle has all it needs; it too shows a gap only with an empty cache. The APK of the kind `debug` is only for a phone of one's own: its key is not secret. The one of the kind `release` is not signed, and is not offered: Google signs what it hands out.

To satisfy rule 10, start one run at the end of each milestone and record its result in the task summary.

## Releases

A release is published as soon as its tag is pushed, so it needs the owner's word.

1. Run the automated build on `main`: the release workflow builds the packages without running a test.
2. Push the tag `release/X.Y.Z`, and give the GitHub release its notes.
3. Approve the run's job "PPA", which waits in the environment `google-play`, as the Android bundle does (#295). It signs the source packages and uploads them to Launchpad, which builds and publishes them.
4. Install the packages of the release and of the PPA in clean systems.
5. Approve the run's job "Google Play", which waits in the environment `google-play`. It sends the Android bundle to the internal track. Then release it to others in Play Console.

### The Android bundle

- **Two jobs.** "Android bundle" builds, and has no secret. "Google Play" signs and uploads, and builds nothing, so that no code of a dependency runs beside the upload key. It runs only when the repository's variable `GOOGLE_PLAY` is `on`.
- **The keys.** The upload key is a secret of the environment `google-play`, which only the tags `release/*` reach, and only once the owner approved the run. Google can replace it. Google makes and keeps the app signing key.
- **Google** gives access by the key of a service account, the secret `PLAY_SERVICE_ACCOUNT_JSON` of the same environment, as in the owner's other apps. The owner chose this over GitHub's own proof (Workload Identity Federation), which stores no key but has to be set up at Google. The account can release those other apps too, so a key that leaks has to be deleted at Google at once. `packaging/android/play-token.sh` makes a token from it that works for Google Play only. It does this itself, because `google-github-actions/auth` makes a token from a key only if the account has another role, `roles/iam.serviceAccountTokenCreator`.
- **Without a bundle** the release is still good: a failure of "Android bundle" shows on the run's page, and "Google Play" does not run (#282).
- **`PLAY_STATUS`**, a variable of the environment, is `draft` or `completed`. Google takes only drafts until the app was published once.
- **By hand:** `packaging/android/apk.sh bundle`, then `packaging/android/sign-bundle.sh`. The first bundle has to go this way, as the upload needs an app that has one.
- Google Play takes each version code once, and only a higher one. A bundle's code is the seconds since 2020-01-01, so that a run that failed can be repeated for the same version.

### The Ubuntu PPA

- **Two jobs.** "PPA packages" makes the source packages with `packaging/linux/ppa.sh`, and has no secret. "PPA" signs and uploads them with `packaging/linux/push-with-key.sh`, and builds nothing. It runs only when the repository's variable `PPA` is `on`.
- **The key** is one of its own, the secret `PPA_SIGNING_KEY` of the environment `google-play`, which only the tags `release/*` reach, and only once the owner approved the run. Whoever holds it can install a program on each user's computer, and Launchpad cannot limit it to one PPA. If it leaks, take it off the owner's page on Launchpad at once. The owner's own key is never put in GitHub.
- **A new key,** before the old one ends or after a leak:
  1. In an empty `GNUPGHOME`, make a key without a passphrase that ends in two years: `gpg --quick-generate-key`, type `rsa4096`, use `sign`, and then `gpg --quick-add-key` for a part with the use `encr`, as Launchpad sends an encrypted mail.
  2. Send it to `keyserver.ubuntu.com`, add its fingerprint on Launchpad under "OpenPGP keys", and follow the mail that Launchpad sends.
  3. Give the output of `gpg --armor --export-secret-keys` straight to `gh secret set PPA_SIGNING_KEY --env google-play`, and delete the folder.
- **By hand:** `packaging/linux/ppa.sh X.Y.Z`, then `packaging/linux/push.sh`, which signs with the owner's own key.
- **A refusal.** Launchpad's server refuses a file at times with "550 … internal server error", and takes it later. The script goes on with the other packages and tries again what was refused, 60 s later and at most 4 times in all (#302). `packaging/linux/push-test.sh` tests it without sending anything. If the job still fails, run it again; Launchpad keeps the packages that it has.

Launchpad takes each package version once. To correct a package of a version, make it again with `PPA_REVISION=2`. The script lists the Ubuntu releases that are served; a new one needs a Rust as new as `rust-version`.

### The snap

- **Two jobs** (#296). "Snap package" makes the snap with `packaging/linux/snap.sh`, and has no secret. The script runs snapcraft, and nothing else, as root: without that, snapcraft cannot install the snap's base (#300). Before it, the job turns off the package variant `amd64v3` of GitHub's Ubuntu, which snapcraft cannot read ([learning](../.learnings/snapcraft-finds-no-amd64v3-packages.md)). The run that is started by hand makes the snap too. "Snap Store" sends it to the channel `edge`, and builds nothing. Both run only when the repository's variable `SNAP` is `on`.
- **The login** is the secret `SNAPCRAFT_STORE_CREDENTIALS` of the environment `google-play`, which only the tags `release/*` reach, and only once the owner approved the run. It may send this snap to `edge` and nothing else, and it ends after a year. Make a new one with `snapcraft export-login --snaps seriousx --channels edge --acls package_access,package_push,package_release --expires <date> <file>`, give the file to `gh secret set`, and delete it. Not with `-` for the file, which puts words around the login.
- **The store page's banner** is `packaging/linux/snap/graphics/banner-720x240.png`. The app's own code draws it: `SERIOUSX_LISTING="$PWD/packaging/linux/snap/graphics" cargo test -p seriousx-app --lib snap_store_banner -- --ignored`.
- **To everybody:** `snapcraft promote seriousx --from-channel edge --to-channel stable`, by the owner. First the store has to connect controllers by itself, and the sign-in has to be safe without the keyring's interface ([record](decisions/snap.md)).

## Steps that need the owner

The agent cannot sign in to a Microsoft account and has no console. Stop and ask the owner at these points:

- M0: run `vulkaninfo` on each target machine that the agent cannot reach.
- M1: complete the device code sign-in.
- M2 to M9: run each acceptance test against the real console.

Write unit tests against recorded responses with all tokens removed, so that most work can continue without the console.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2027-01-02 | Changed | The PPA's upload tries again what Launchpad refused (#302). |
| 2027-01-02 | Added | The banner of the snap's store page (#296). |
| 2027-01-02 | Changed | The snap's job turns off the package variant `amd64v3` (#300). |
| 2027-01-02 | Changed | The snap's script runs snapcraft as root (#300). |
| 2027-01-02 | Changed | The run started by hand makes the snap too (#300). |
| 2026-12-30 | Added | The snap in a release, and its login (#296). |
| 2026-12-30 | Changed | The release workflow signs and uploads the packages of the PPA, with a key of its own (#295). |
| 2026-12-28 | Changed | The sign-in to Google Play uses the key of a service account (#279). |
| 2026-12-27 | Changed | The checksums of the Java libraries come from an empty cache, and a release does not fail with its Android bundle (#282). |
| 2026-12-27 | Added | How the Android app is built (#267). |
| 2026-12-27 | Added | The Android bundle in a release, and its keys (#279). |
| 2026-12-26 | Added | The steps of a release, with the PPA (#219). |
| 2026-12-12 | Changed | Automated build: a Linux build no longer needs `libudev-dev`, which only `gilrs` used (#193). |
| 2026-12-11 | Changed | Other projects' source code is cited, not stored, as the owner asked. |
| 2026-12-11 | Changed | `NOTICE` lists each project once, as the owner asked. |
| 2026-12-11 | Changed | Automated build: the release workflow runs on a pushed release tag, as the owner asked. |
| 2026-12-10 | Changed | Automated build: the system packages a Linux build needs. |
| 2026-12-10 | Created | The eleven agent rules and the owner steps from the owner's handover, and the owner's decision that the automated build runs only by hand during development. |
