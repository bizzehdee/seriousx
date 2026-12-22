# Listing the controllers always takes 0.6 s

Established: 2026-12-22, by timing it on Linux with a release build and one controller connected (#241).

- `seriousx_input::controller_names` waits its full `LISTING` time, 600 ms, whatever is connected: Windows.Gaming.Input reports its controllers only 0.2 to 0.3 s after the start (T145), and nothing says that the last one was reported. Four runs took 613 to 615 ms.
- The draw thread also draws the video. A wait there stops the window, and in a session the picture. The settings called it there until #241; they now use `ControllerList`, which lists on a thread of its own.
- `decoder_names` takes about 10 ms the first time, as it looks for FFmpeg, and under 1 µs after that.
