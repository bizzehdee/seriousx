//! The `seriousx` binary.

use std::process::ExitCode;

use clap::Parser;
use seriousx_app::cli::{self, Cli};

fn main() -> ExitCode {
    cli::run(Cli::parse())
}
