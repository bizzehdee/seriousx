# The repository uses SHA-256 object IDs

Established: 2026-12-26, with git 2.53 and 2.98 (#219).

`git bundle verify` says "The bundle uses this hash algorithm: sha256". `git init` makes a SHA-1 repository by default, and a fetch of a bundle into it fails with:

```
fatal: pack is corrupted (SHA1 mismatch)
error: index-pack died
```

Nothing is corrupted: `git fsck` is clean. Use `git init --object-format=sha256`, or `git clone`, which takes the format of its source. A service that fetches the repository needs a git that knows SHA-256.
