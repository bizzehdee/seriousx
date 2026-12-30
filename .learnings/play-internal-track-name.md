# Google Play's internal testing track is not "qa" to its service

Established: 2026-12-30, from the first run of the job "Google Play" (#279).

- Google's guide to tracks names the internal testing track `qa`. The service answered `404: Track not found: qa.` for an app that already had bundles in internal testing.
- The scripts use `internal`, the older name. The service took it for 0.5.1 on the same day.
- An edit that is not committed changes nothing on Google Play, so a run that fails at the track leaves no release there.
- A job run again uses the workflow and the scripts of its tag. A fix on `main` reaches Google Play only with a new tag.
