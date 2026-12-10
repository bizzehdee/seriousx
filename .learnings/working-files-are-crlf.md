# Working files on Windows have CRLF line endings

Established: 2026-12-10.

`.gitattributes` sets `* text=auto`, and Git for Windows has `core.autocrlf=true` by default. A file is stored with LF in the repository, and has CRLF in the working directory after a checkout. A file that a tool has just written with LF keeps LF until Git touches it again, so both forms exist side by side.

A script that edits a file by pattern must accept both: match a line end with `\r?\n`, not with `\n`. A `perl -0pi` substitution written for `\n` finds nothing in a CRLF file, and reports no error.

`git add` prints "LF will be replaced by CRLF the next time Git touches it" for the LF files. The message is harmless.
