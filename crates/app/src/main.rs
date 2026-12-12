//! The `seriousx` binary.

use std::process::ExitCode;

use seriousx_app::{
    cli::{self, Cli},
    performance,
};

fn main() -> ExitCode {
    // First, for the start-up time of `play --measure` (T153).
    performance::note_start();
    cli::run(Cli::parse())
}
