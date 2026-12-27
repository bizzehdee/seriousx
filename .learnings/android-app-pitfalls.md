# What surprises in an Android app with winit

Established: 2026-12-27, while building the app (#267).

- `winit` 0.30 passes a stick's movement on as a finger's. The activity takes a controller's events before `winit` sees them (`Controllers.java`).
- `winit` allows one event loop in a process, and Android keeps the process when the activity is destroyed. So the activity ends the process.
- A finger does not move the pointer before it presses, so what waits for `pointer.delta()` never shows. The session bar did not.
- The Android 12 emulator's Vulkan driver reports `max_buffer_size` 0, and `wgpu` then gives no device. Use the image of Android 16.
- `adb shell uinput -` makes a virtual controller for a test, with number codes for the keys and axes. The names in letters gave an error in its parser.
