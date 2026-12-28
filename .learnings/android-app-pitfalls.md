# What surprises in an Android app with winit

Established: 2026-12-27, while building the app (#267).

- `winit` 0.30 passes a stick's movement on as a finger's. The activity takes a controller's events before `winit` sees them (`Controllers.java`).
- `winit` allows one event loop in a process, and Android keeps the process when the activity is destroyed. So the activity ends the process.
- Android may make a new activity before it destroys the old one, as with `--activity-clear-task`. The second one then waits for ever in `GameActivity.onCreate` (#268). It ends the process instead, and `stateNotNeeded` in the manifest makes Android start it again.
- A finger does not move the pointer before it presses, so what waits for `pointer.delta()` never shows. The session bar did not.
- The Android 12 emulator's Vulkan driver reports `max_buffer_size` 0, and `wgpu` then gives no device. Use the image of Android 16.
- A program run with `adb shell` is not like an app: it has no binder threads, so a phone's MediaCodec takes a few frames and then has no room, and freed memory goes back at once, so each 3 MB picture costs 4 ms more. The decoder's test sets both. The emulator shows neither.
- Not every phone's Vulkan driver allows a view of the surface in another format (`DownlevelFlags::SURFACE_VIEW_FORMATS`). `wgpu` then panics in `Surface::configure`, so take a surface format that needs no view (#270).
- Android's allocator gives large freed blocks back to the system, so a picture of 1440p took 7 ms to copy in place of 2 ms. Holding the decoder's buffer that long also made its pictures come two and three at a time. `mallopt` with `M_CACHE_SIZE_MAX` and `M_CACHE_COUNT_MAX` keeps them (#272).
- `low-latency` is not always faster: the decoder of a phone with Google's own chip took 14.5 ms with it and 11.5 ms without (#272). Measure it on the phone.
- egui's `safe_area_insets` move only its popups, areas and windows. The root `Ui` still has the whole window, so a screen has to be drawn in a child with `content_rect` (#273).
- An app of the category "game" gets 60 refreshes per second on a 120 Hz screen until it calls `Surface.setFrameRate` (#275). A present in mailbox mode hides the loss from the client's own count. `dumpsys SurfaceFlinger --latency '<layer>'` gives the times at which frames reached the screen.
- `sensorLandscape` is only a request. A phone can be set to ignore it, and then shows the app as a strip when held upright (#271). Reproduce it in the emulator with `wm set-ignore-orientation-request true` and `settings put system user_rotation 0`. The window's size then changes while the app runs.
- `adb shell uinput -` makes a virtual controller for a test, with number codes for the keys and axes. The names in letters gave an error in its parser.
- Gradle writes a checksum only for what it reads in that run. With a filled cache it left out four parent and BOM files of its plugins, so the list worked on the computer that wrote it and failed on GitHub's (#282). Write and test the list with an empty `GRADLE_USER_HOME`.
- An app that the browser or another app covers loses its network a few seconds later, while it still runs, and is frozen after about 20 seconds (seen on a phone, #287). A request made then fails like one with no network. What waits for the user in the browser has to ask again.
