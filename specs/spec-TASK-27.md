# T27: Subcommand that lists the consoles

## Source

- Phase document: [Phase 3](../tasks/task_phase_3.md).
- [Features](../docs/features.md): "Command-line tool". Owner's decision: the tool is a set of subcommands of `seriousx`.

## Scope

In scope:

- `seriousx consoles`: uses the stored sign-in, requests the console list (T23) and prints each console with its name, server ID, type and power state.
- A clear error when no sign-in is stored, or the stored one no longer works. The subcommand does not start a sign-in itself.
- `--config <PATH>`, as `sign-in` has.

Out of scope:

- A machine-readable output format.

## Output

```
Consoles on the account: 1

Living room
  Server ID    F000000000000001
  Type         XboxSeriesX
  Power state  ConnectedStandby
```

With no console: `The streaming service lists no console for the account.` When the service has more consoles than it sent, a last line says so.

## Privacy

The output holds the names and server IDs of the user's consoles and goes to the user's terminal only. No token is printed.

## Units of work

1. **Stored sign-in.** One function that makes a `TokenManager` use the stored sign-in, with the two errors that tell the user to run `sign-in`. The `session` subcommand (T28) uses it too.
2. **Listing.** The function that requests and prints the list.
3. **Command line.** The `consoles` subcommand; the setup that `sign-in` and the new subcommand share.
4. **Documents.** [Features](../docs/features.md).

## Tests

Against a local server: the output for two consoles, for none, and for an incomplete list; no token in the output; a failed request is an error. The stored sign-in: missing, rejected, working. The command line parses `consoles` with and without `--config`.

## Done when

- The tests pass on Windows and on Linux, with `fmt` and `clippy` clean.
- `seriousx consoles --help` describes the subcommand.
