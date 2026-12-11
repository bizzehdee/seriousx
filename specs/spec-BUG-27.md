# BUG-27: The native backend lists controllers by another name than it reports them

## Source

[B27](../tasks/bugs.md).

## Behaviour

On Linux, `NativeControllers::controllers()` lists each controller by the kernel's name, as `Event::Connected` gives it. The database line's name is no longer used for it.

## Tests

None new: the list is built in the reader thread from the device's name, kept beside the device; the change is one field. The checks cover the build.

## Done when

The checks pass.
