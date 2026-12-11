# T127: An own command-line parser

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). The owner's decision in T106 ([record](../docs/decisions/t106-crate-review.md)): an own command-line parser in place of `clap`, with the same subcommands, options, help and version text and range checks.

## Behaviour

- A new module `crates/app/src/args.rs` parses the arguments against a table of the subcommands and their options, which `cli.rs` defines next to the `Cli` and `Command` types; the help text is built from the same table, so that the options and their help cannot drift apart.
- The same command line as with `clap`:
  - Seven subcommands, and the UI when there is none; `help` and `help <subcommand>`.
  - Options as `--name value` or `--name=value`; `--verbose` before or after the subcommand; `-h`/`--help` anywhere, for the help of the subcommand given so far; `-V`/`--version` before a subcommand, printing `seriousx <version>`.
  - The same defaults, the same ranges (`--timeout` 1 to 3600, `--seconds` 1 to 3600), the same accepted values of `--present-mode`, the same check of `--input-device`, and `--output` required by `record`.
  - Paths are taken as the system gives them, without a conversion to UTF-8.
- Errors: an unknown subcommand or option, an option given twice, a missing value, a value out of range or not accepted, or a missing required option is written to standard error as `error: ...`, with the usage line and "For more information, try '--help'.", and the process ends with exit code 2. Help and version go to standard output with exit code 0.
- Changes from `clap`, which the help shows: `-h` prints the same full help as `--help`; no colours; the program is named `seriousx` in the usage line, whatever the file is called.
- `clap` leaves the pins, the app's dependencies and `Cargo.lock`.

## Units of work

1. **Parser.** `args.rs` and the table in `cli.rs`; `Cli::parse` and `Cli::try_parse_from` keep their names, so `main.rs` and the tests change little. The existing command-line tests keep their meaning, with error kinds of the own type. New tests: `--name=value` and `--name value`, an option given twice, `help <subcommand>`, `--version`, the help listing each subcommand and each option of a subcommand with its default. Done when the workspace checks pass on Windows and Linux.
2. **Documents.** The Command line row of `docs/stack.md`, and the Command-line tool section of `docs/features.md` if it names `clap`.

## Done when

- The checks pass on both systems; `clap` is gone from `Cargo.lock`; `seriousx --help`, `seriousx play --help`, `seriousx --version` and an error run by hand print as above.
