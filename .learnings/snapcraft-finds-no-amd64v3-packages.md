# snapcraft finds no package where apt uses the variant amd64v3

Established: 2027-01-02, from a snap that could not be made on GitHub (#300).

- snapcraft 9.3.0 looks up `stage-packages` with an apt of its own, 2.8.4, in the lists that the system's apt fetched. Where `APT::Architecture-Variants` is `amd64v3`, as on GitHub's `ubuntu-26.04`, those lists are named `binary-amd64v3_Packages`. The older apt does not know variants, sees 0 packages and says "Stage package not found in part 'seriousx': libvulkan1", the first name of the list. The package is not missing.
- Tried with snapcraft's own code on copies of the lists: plain `amd64` gave 6,486 packages, the same list under the name of `amd64v3` gave none. The runner's `mirror+file:` source makes no difference.
- So the snap's jobs clear the setting and fetch the lists again. A clean container of Ubuntu 26.04 has no such setting, so a snap made there does not show the fault.
- Without root, snapcraft also fails to install the base and each `default-provider`: "access denied (try with sudo)". It installs them one at a time, so each one put in beforehand only shows the next. `packaging/linux/snap.sh` runs it with `sudo`.
