# T127: An own command-line parser

## Spec

[spec-TASK-127](../specs/spec-TASK-127.md)

## Work carried out

1. **Parser.** `crates/app/src/args.rs`: `parse` reads the arguments against a `ProgramSpec` table of global flags and subcommands with their options, and gives `Matches`; `help_text` builds the help from the same table; `ArgsError` carries the help, the version or a usage error with its kind, and `exit` prints it and ends the process (0 for help and version on standard output, 2 for an error on standard error). Option values stay `OsString`, so a path need not be UTF-8; `--name=value` splits at the first `=` in the system's encoding.
2. **Command line.** `cli.rs`: the table `PROGRAM`, with the help text of every subcommand and option as before; `Cli::parse` and `Cli::try_parse_from` keep their names; `Values` reads each option into its type with the same checks (seconds from 1 to the maximum, the four present modes, `InputDeviceName::new`). `clap` left the pins, `main.rs` and `Cargo.lock`, with its five other packages.
3. **Tests.** The 23 existing command-line tests keep their meaning with the own error kinds. New: six in `args.rs` (a value after the option or an equals sign, an equals sign inside a value, a global flag before or after the subcommand, eight usage errors with their kinds, help and version, a subcommand's help by `--help` or `help <name>`), and two in `cli.rs` (the help lists every subcommand and every option; the defaults the help shows are the constants the parser uses).
4. **Documents.** The Command line row of `docs/stack.md`.

## Deviations from the spec

- The spec named a new test of `--version`; it is in the `args.rs` help and version test, on the test table's version.
- The help text differs from `clap`'s where the spec said it would (`-h` gives the full help, no colours, `seriousx` in the usage line), and also: each option's help keeps its final full stop, `help`'s summary says "subcommand" rather than "subcommand(s)", and the options of a subcommand come before `--verbose` rather than after the first.

## Verification

- On Windows: 588 tests passed, none failed; in WSL: 615 tests passed, none failed; `cargo fmt`, `cargo clippy` with warnings as errors, and the build pass on both, for T125, T126 and T127 together.
- By hand on Windows: `seriousx --help` and `seriousx play --help` print the help above with exit code 0; `seriousx --version` prints `seriousx 0.1.0`; `seriousx record --seconds 0 --output a` prints "error: invalid value '0' for '--seconds <SECONDS>': 0 is not in 1..=3600" with the usage line and exit code 2; `seriousx nope` prints "error: unrecognized subcommand 'nope'" with exit code 2.

## Not verified

- An argument that is not valid UTF-8, on either system: the path is kept by the code, but no test passes one.

## Follow-up

None.
