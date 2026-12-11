//! The `seriousx` binary.

use std::process::ExitCode;

use seriousx_app::cli::{self, Cli};

fn main() -> ExitCode {
    cli::run(Cli::parse())
}
