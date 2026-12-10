//! The command line of the `seriousx` binary.

use std::{
    error::Error,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

use clap::{CommandFactory, Parser, Subcommand};
use seriousx_auth::{AuthClient, AuthError, Endpoints, StoreError, TokenManager};
use seriousx_signalling::SignallingClient;
use tokio::runtime::Runtime;

use crate::{
    config::{self, ConfigError},
    consoles::{self, ConsolesError},
    session::{self, SessionError},
    sign_in::{self, SignInError},
    sign_out::{self, SignOutError},
    store::{self, OpenedStore},
    stored_sign_in::{self, StoredSignInError},
};

/// The owner's default for the wait of the `session` subcommand.
const DEFAULT_SESSION_TIMEOUT_SECS: u64 = 60;
const MAX_SESSION_TIMEOUT_SECS: u64 = 3600;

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
        /// The configuration file to read in place of the default one. Without a
        /// configuration file, the built-in settings apply.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
    },
    /// Delete the stored sign-in. Needs no configuration file.
    SignOut,
    /// List the consoles on the account.
    ///
    /// Uses the stored sign-in. Run `sign-in` first.
    Consoles {
        /// The configuration file to read in place of the default one. Without a
        /// configuration file, the built-in settings apply.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
    },
    /// Start a session on a console, report when it is ready, and stop it.
    ///
    /// Uses the stored sign-in. Run `sign-in` first.
    Session {
        /// The console: its name or its server ID, as `consoles` prints them.
        /// Not needed when the account has one console.
        #[arg(long, value_name = "NAME_OR_ID")]
        console: Option<String>,
        /// How many seconds to wait for the session to be ready.
        #[arg(
            long,
            value_name = "SECONDS",
            default_value_t = DEFAULT_SESSION_TIMEOUT_SECS,
            value_parser = clap::value_parser!(u64).range(1..=MAX_SESSION_TIMEOUT_SECS)
        )]
        timeout: u64,
        /// The configuration file to read in place of the default one. Without a
        /// configuration file, the built-in settings apply.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
    },
}

/// A command failed.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// The configuration could not be loaded.
    #[error(transparent)]
    Config(#[from] ConfigError),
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
    /// The stored sign-in could not be used.
    #[error(transparent)]
    StoredSignIn(#[from] StoredSignInError),
    /// The console list failed.
    #[error(transparent)]
    Consoles(#[from] ConsolesError),
    /// The session failed.
    #[error(transparent)]
    Session(#[from] SessionError),
    /// The output could not be written.
    #[error("the output could not be written")]
    Output(#[from] io::Error),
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
        Some(Command::Consoles { config }) => run_consoles(config.as_deref()),
        Some(Command::Session {
            console,
            timeout,
            config,
        }) => run_session(
            console.as_deref(),
            Duration::from_secs(timeout),
            config.as_deref(),
        ),
        None => Cli::command().print_help().map_err(CliError::Output),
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

/// What every subcommand that calls a service starts from.
struct Start {
    client: AuthClient,
    store: OpenedStore,
    runtime: Runtime,
}

fn start(config_path: Option<&Path>) -> Result<Start, CliError> {
    let config = match config_path {
        // A file that the user named must exist.
        Some(path) => config::load(path)?,
        None => config::load_default()?,
    };
    let client = AuthClient::new(config.auth.client_id, Endpoints::production())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::Setup(Box::new(error)))?;
    let store = store::open_store()?;
    Ok(Start {
        client,
        store,
        runtime,
    })
}

fn run_sign_in(config_path: Option<&Path>) -> Result<(), CliError> {
    let Start {
        client,
        store,
        runtime,
    } = start(config_path)?;
    store.write_notice(&mut io::stdout().lock())?;
    let manager = TokenManager::new(client, store.store, Arc::new(SystemTime::now));
    runtime.block_on(sign_in::sign_in(
        &manager,
        tokio::time::sleep,
        SystemTime::now,
        &mut io::stdout().lock(),
    ))?;
    Ok(())
}

fn run_consoles(config_path: Option<&Path>) -> Result<(), CliError> {
    let (manager, client, runtime) = start_signed_in(config_path)?;
    runtime.block_on(async {
        stored_sign_in::use_stored_sign_in(&manager).await?;
        consoles::list_consoles(&client, &mut io::stdout().lock()).await?;
        Ok(())
    })
}

fn run_session(
    console: Option<&str>,
    timeout: Duration,
    config_path: Option<&Path>,
) -> Result<(), CliError> {
    let (manager, client, runtime) = start_signed_in(config_path)?;
    runtime.block_on(async {
        stored_sign_in::use_stored_sign_in(&manager).await?;
        session::run_session(
            &client,
            console,
            timeout,
            tokio::time::sleep,
            Instant::now,
            &mut io::stdout().lock(),
        )
        .await?;
        Ok(())
    })
}

/// What a subcommand that needs the stored sign-in starts from.
fn start_signed_in(
    config_path: Option<&Path>,
) -> Result<(Arc<TokenManager>, SignallingClient, Runtime), CliError> {
    let Start {
        client,
        store,
        runtime,
    } = start(config_path)?;
    let manager = Arc::new(TokenManager::new(
        client,
        store.store,
        Arc::new(SystemTime::now),
    ));
    let client = SignallingClient::new(Arc::clone(&manager))
        .map_err(|error| CliError::Setup(Box::new(error)))?;
    Ok((manager, client, runtime))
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
    fn consoles_takes_an_optional_configuration_path() {
        let cli = Cli::try_parse_from(["seriousx", "consoles"]).unwrap();
        assert_eq!(cli.command, Some(Command::Consoles { config: None }));

        let cli = Cli::try_parse_from(["seriousx", "consoles", "--config", "some.toml"]).unwrap();
        assert_eq!(
            cli.command,
            Some(Command::Consoles {
                config: Some(PathBuf::from("some.toml"))
            })
        );
    }

    #[test]
    fn session_waits_sixty_seconds_by_default_on_the_one_console() {
        let cli = Cli::try_parse_from(["seriousx", "session"]).unwrap();

        assert_eq!(
            cli.command,
            Some(Command::Session {
                console: None,
                timeout: 60,
                config: None
            })
        );
    }

    #[test]
    fn session_takes_a_console_a_timeout_and_a_configuration_path() {
        let cli = Cli::try_parse_from([
            "seriousx",
            "session",
            "--console",
            "Living room",
            "--timeout",
            "120",
            "--config",
            "some.toml",
        ])
        .unwrap();

        assert_eq!(
            cli.command,
            Some(Command::Session {
                console: Some("Living room".to_owned()),
                timeout: 120,
                config: Some(PathBuf::from("some.toml"))
            })
        );
    }

    #[test]
    fn a_session_timeout_outside_its_limits_is_a_usage_error() {
        for timeout in ["0", "3601", "soon"] {
            let error =
                Cli::try_parse_from(["seriousx", "session", "--timeout", timeout]).unwrap_err();

            assert_eq!(error.kind(), ErrorKind::ValueValidation, "{timeout}");
        }
        // A negative number is read as an option that does not exist.
        assert!(Cli::try_parse_from(["seriousx", "session", "--timeout", "-1"]).is_err());
        assert!(Cli::try_parse_from(["seriousx", "session", "--timeout", "3600"]).is_ok());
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
    fn a_named_configuration_file_that_is_missing_is_an_error() {
        let path = std::env::temp_dir().join("seriousx-cli-test-no-such-file.toml");

        let error = run_sign_in(Some(&path)).unwrap_err();

        let mut text = Vec::new();
        write_error(&mut text, &error).unwrap();
        let text = String::from_utf8(text).unwrap();
        assert!(text.contains("does not exist"), "{text}");
        assert!(text.contains(&path.display().to_string()), "{text}");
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
