# The console can change the picture size at the start of a session

Established: 2026-12-10, from a recording made with `seriousx record` on the Linux machine (T63, bug B5).

- The sequence parameter sets of the recording declared 2560 by 1440 for frames 0 and 1, 1280 by 720 for frames 2 to 12, and 2560 by 1440 from frame 13, an IDR picture. A script read them from the file.
- `gpu-video` decoded across both changes without an error and gave pictures of the new size.
- Earlier recordings, made on Windows, were read as one size. How often the console changes size is not known.
- So nothing may assume that every picture of a session has the size of the first: not a test, not the renderer's textures, not a recording tool.
