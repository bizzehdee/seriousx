# BUG-25: The controller database's lookup takes a mapping of another bus

## Source

[B25](../tasks/bugs.md).

## Behaviour

`Database::find` looks for the exact GUID, then the same vendor and product on the same bus with any version, the lowest version first. It no longer falls back to another bus: a controller with no line for its bus is read by the kernel's layout on Linux, and on Windows by what T148 does for a controller the database lacks.

## Tests

The lookup test changed: another version on the same bus is found, the same device on another bus is not.

## Done when

The checks pass. On Windows, T148's behaviour for a controller found only on another bus changes in the same way; Windows's GUIDs from Windows.Gaming.Input name the bus as SDL does there.
