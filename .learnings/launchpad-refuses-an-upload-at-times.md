# Launchpad refuses an upload at times

Established: 2027-01-02, from the logs of the job "PPA" for 0.5.2 to 0.5.4 (#302).

- The server answered the first file of the second package with `550 Requested action not taken: internal server error`, about 10 s after that transfer began. It did so on the first attempt for 0.5.3 and on both for 0.5.4. The same files of 0.5.3 went through minutes later.
- It was the second package each time, and never the first. So an upload that has just ended seems to matter, but it is not enough alone: three packages went within 22 s on the second attempt for 0.5.3.
- The note on `passive_ftp` under it is no finding: `dput` prints it for every 5xx answer.
- Launchpad had the same fault in 2023, on its side: <https://bugs.launchpad.net/bugs/2043679>. Its cause now is unknown.
- One `dput` with several packages ends at the first error, so those after it are never sent. It leaves `<package>.ppa.upload` beside each package that it sent.
- A job run again starts with the first package, which Launchpad has already, and so can fail at the second again. It also keeps the script of its tag.
