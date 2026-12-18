//! The `seriousx` binary.

// A GUI program, so that Windows opens no terminal with the window (#204);
// the subcommands write to the terminal they are started from instead.
#![windows_subsystem = "windows"]

use std::process::ExitCode;

use seriousx_app::{
    cli::{self, Cli},
    performance,
};

fn main() -> ExitCode {
    // First, for the start-up time of `play --measure` (T153).
    performance::note_start();
    seriousx_terminal_attach::attach_to_parent_terminal();
    cli::run(Cli::parse())
}
