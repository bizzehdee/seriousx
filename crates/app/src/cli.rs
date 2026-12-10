//! The command line of the `seriousx` binary.

use std::{
    error::Error,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::SystemTime,
};

use clap::{CommandFactory, Parser, Subcommand};
use seriousx_auth::{AuthClient, AuthError, Endpoints, StoreError, TokenManager};

use crate::{
    config::{self, ConfigError},
    sign_in::{self, SignInError},
    sign_out::{self, SignOutError},
    store,
};

/// SeriousX: a native Xbox Remote Play client.
#[derive(Debug, Parser)]
#[command(name = "seriousx", version)]
pub struct Cli {
    /// The command to run.
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// The subcommands of the binary.
#[derive(Debug, Subcommand, PartialEq, Eq)]
pub enum Command {
    /// Sign in with a Microsoft account and print when the tokens expire.
    ///
    /// Uses the stored sign-in when there is one, and stores a new one.
    SignIn {
        /// The configuration file to read in place of the default one.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
    },
    /// Delete the stored sign-in. Needs no configuration file.
    SignOut,
}

/// A command failed.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// The configuration file does not exist. The text shows how to create it.
    #[error(
        "the configuration file {} does not exist\n\
         Create it with these two lines, and put your client ID between the quotes:\n\n\
         [auth]\n\
         client_id = \"\"",
        .path.display()
    )]
    MissingConfig {
        /// The path that was tried.
        path: PathBuf,
    },
    /// The configuration could not be loaded.
    #[error(transparent)]
    Config(ConfigError),
    /// The HTTP client or the async runtime could not be created.
    #[error("the command could not start")]
    Setup(#[source] Box<dyn Error + Send + Sync>),
    /// No store for the sign-in could be opened.
    #[error("the store for the sign-in could not be opened")]
    Store(#[from] StoreError),
    /// The sign-in failed.
    #[error(transparent)]
    SignIn(#[from] SignInError),
    /// The sign-out failed.
    #[error(transparent)]
    SignOut(#[from] SignOutError),
}

impl From<ConfigError> for CliError {
    fn from(error: ConfigError) -> Self {
        match error {
            ConfigError::NotFound { path } => CliError::MissingConfig { path },
            other => CliError::Config(other),
        }
    }
}

impl From<AuthError> for CliError {
    fn from(error: AuthError) -> Self {
        CliError::Setup(Box::new(error))
    }
}

/// Runs the parsed command line and returns the exit status of the process.
pub fn run(cli: Cli) -> ExitCode {
    let result = match cli.command {
        Some(Command::SignIn { config }) => run_sign_in(config.as_deref()),
        Some(Command::SignOut) => run_sign_out(),
        None => Cli::command()
            .print_help()
            .map_err(|error| CliError::SignIn(SignInError::Output(error))),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // Nothing more can be done when standard error is closed.
            let _ = write_error(&mut io::stderr().lock(), &error);
            ExitCode::FAILURE
        }
    }
}

fn run_sign_in(config_path: Option<&Path>) -> Result<(), CliError> {
    let default_path;
    let path = match config_path {
        Some(path) => path,
        None => {
            default_path = config::default_path()?;
            &default_path
        }
    };
    let config = config::load(path)?;
    let client = AuthClient::new(config.auth.client_id, Endpoints::production())?;

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::Setup(Box::new(error)))?;
    let opened = store::open_store()?;
    opened
        .write_notice(&mut io::stdout().lock())
        .map_err(SignInError::Output)?;
    let manager = TokenManager::new(client, opened.store, Arc::new(SystemTime::now));
    runtime.block_on(sign_in::sign_in(
        &manager,
        tokio::time::sleep,
        SystemTime::now,
        &mut io::stdout().lock(),
    ))?;
    Ok(())
}

fn run_sign_out() -> Result<(), CliError> {
    let opened = store::open_store()?;
    sign_out::sign_out(opened.store.as_ref(), &mut io::stdout().lock())?;
    Ok(())
}

/// Writes the error and each of its causes, one per line.
fn write_error(out: &mut impl Write, error: &dyn Error) -> io::Result<()> {
    writeln!(out, "Error: {error}")?;
    let mut cause = error.source();
    while let Some(error) = cause {
        writeln!(out, "  caused by: {error}")?;
        cause = error.source();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::error::ErrorKind;

    use super::*;

    #[test]
    fn sign_in_takes_a_configuration_path() {
        let cli = Cli::try_parse_from(["seriousx", "sign-in", "--config", "some.toml"]).unwrap();

        assert_eq!(
            cli.command,
            Some(Command::SignIn {
                config: Some(PathBuf::from("some.toml"))
            })
        );
    }

    #[test]
    fn sign_out_takes_no_option() {
        let cli = Cli::try_parse_from(["seriousx", "sign-out"]).unwrap();
        assert_eq!(cli.command, Some(Command::SignOut));

        assert!(Cli::try_parse_from(["seriousx", "sign-out", "--config", "some.toml"]).is_err());
    }

    #[test]
    fn no_subcommand_parses_to_none() {
        let cli = Cli::try_parse_from(["seriousx"]).unwrap();

        assert_eq!(cli.command, None);
    }

    #[test]
    fn an_unknown_subcommand_is_a_usage_error() {
        let error = Cli::try_parse_from(["seriousx", "no-such-command"]).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::InvalidSubcommand);
    }

    #[test]
    fn a_missing_configuration_file_explains_how_to_create_it() {
        let path = std::env::temp_dir().join("seriousx-cli-test-no-such-file.toml");

        let error = run_sign_in(Some(&path)).unwrap_err();

        let mut text = Vec::new();
        write_error(&mut text, &error).unwrap();
        let text = String::from_utf8(text).unwrap();
        assert!(text.contains(&path.display().to_string()), "{text}");
        assert!(text.contains("[auth]\nclient_id = \"\""), "{text}");
    }

    #[test]
    fn an_error_is_written_with_its_causes() {
        let error = CliError::Setup(Box::new(io::Error::other("the cause")));

        let mut text = Vec::new();
        write_error(&mut text, &error).unwrap();

        assert_eq!(
            String::from_utf8(text).unwrap(),
            "Error: the command could not start\n  caused by: the cause\n"
        );
    }
}
