//! The command line of the `seriousx` binary.

use std::{
    error::Error,
    fs::{self, OpenOptions},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

use clap::{Parser, Subcommand, ValueEnum};
use seriousx_auth::{AuthClient, AuthError, Endpoints, StoreError, TokenManager};
use seriousx_core::PresentMode;
use seriousx_input::{DeviceChoice, GamepadError, controller_names};
use seriousx_signalling::{KEEPALIVE_INTERVAL, SignallingClient};
use seriousx_transport::{KEYFRAME_INTERVAL, WebRtcTransport};
use tokio::runtime::Runtime;

use crate::settings_screen::InputPick;
use crate::{
    capture::Capture,
    config::{self, Config, ConfigError, InputDeviceName, InputDeviceNameError},
    console_prompt,
    consoles::{self, ConsolesError},
    controllers, logging,
    play::{self, PlayError, PlayOptions, SignedIn},
    record::{self, RecordError, RecordOptions},
    session::{self, SessionError},
    sign_in::{self, SignInError},
    sign_out::{self, SignOutError},
    store::{self, OpenedStore},
    stored_sign_in::{self, StoredSignInError},
};

/// The owner's default for the wait of the `session` subcommand.
const DEFAULT_SESSION_TIMEOUT_SECS: u64 = 60;
const MAX_SESSION_TIMEOUT_SECS: u64 = 3600;
/// Long enough for `ffplay` to show the screen, short enough for a small file.
const DEFAULT_RECORD_SECS: u64 = 10;
const MAX_RECORD_SECS: u64 = 3600;

/// SeriousX: a native Xbox Remote Play client.
///
/// Without a command, the window of the UI opens.
#[derive(Debug, Parser)]
#[command(name = "seriousx", version)]
pub struct Cli {
    /// Write the client's progress messages to standard error.
    ///
    /// They hold no token, session description or network address.
    #[arg(long, global = true)]
    pub verbose: bool,
    /// The command to run. Without one, the UI opens.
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
    /// List the connected controllers by the names that `--input-device` takes.
    ///
    /// Needs no configuration file, no sign-in and no network.
    Controllers,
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
    /// Connect to a console and write its video to a file.
    ///
    /// The file is a raw H.264 stream, which `ffplay` plays. It shows what the
    /// console screen showed. Uses the stored sign-in. Run `sign-in` first.
    Record {
        /// The file to write. It must not exist.
        #[arg(long, value_name = "PATH")]
        output: PathBuf,
        /// The console: its name or its server ID, as `consoles` prints them.
        /// Not needed when the account has one console.
        #[arg(long, value_name = "NAME_OR_ID")]
        console: Option<String>,
        /// How many seconds of video to write.
        #[arg(
            long,
            value_name = "SECONDS",
            default_value_t = DEFAULT_RECORD_SECS,
            value_parser = clap::value_parser!(u64).range(1..=MAX_RECORD_SECS)
        )]
        seconds: u64,
        /// How many seconds to wait for the session to be ready, and for each
        /// answer of the console while connecting.
        #[arg(
            long,
            value_name = "SECONDS",
            default_value_t = DEFAULT_SESSION_TIMEOUT_SECS,
            value_parser = clap::value_parser!(u64).range(1..=MAX_SESSION_TIMEOUT_SECS)
        )]
        timeout: u64,
        /// A new folder for what the console sends besides video: its session
        /// description and network addresses while connecting, and each message
        /// on the message channel. It must not exist.
        ///
        /// For recording test fixtures. The files hold network addresses and can
        /// name what the console is running. Keep the folder private.
        #[arg(long, value_name = "FOLDER")]
        capture: Option<PathBuf>,
        /// The configuration file to read in place of the default one. Without a
        /// configuration file, the built-in settings apply.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
    },
    /// Open a window that shows the video of a console.
    ///
    /// Uses the stored sign-in. Run `sign-in` first. Closing the window ends the
    /// session. With `--decoder=test-pattern` it shows the test pattern and needs
    /// no sign-in and no console.
    Play {
        /// The console: its name or its server ID, as `consoles` prints them.
        /// Not needed when the account has one console.
        #[arg(long, value_name = "NAME_OR_ID")]
        console: Option<String>,
        /// How many seconds to wait for the session to be ready, and for each
        /// answer of the console while connecting.
        #[arg(
            long,
            value_name = "SECONDS",
            default_value_t = DEFAULT_SESSION_TIMEOUT_SECS,
            value_parser = clap::value_parser!(u64).range(1..=MAX_SESSION_TIMEOUT_SECS)
        )]
        timeout: u64,
        /// The only decoder to try, by name. Replaces `decoder` of the
        /// configuration file. Without either, the client selects one.
        #[arg(long, value_name = "NAME")]
        decoder: Option<String>,
        /// The only renderer to try, by name. Replaces `renderer` of the
        /// configuration file. Without either, the client selects one.
        #[arg(long, value_name = "NAME")]
        renderer: Option<String>,
        /// How finished pictures reach the display. Replaces `present_mode`
        /// of the configuration file. Without either, no-tearing.
        #[arg(long, value_name = "MODE", value_enum)]
        present_mode: Option<PresentModeArg>,
        /// The controller to follow, by its name as `controllers` prints it,
        /// or "keyboard and mouse" to send the window's keyboard and mouse.
        /// Replaces `input_device` of the configuration file. Without either,
        /// the first controller is followed.
        #[arg(long, value_name = "NAME", value_parser = parse_input_device)]
        input_device: Option<InputDeviceName>,
        /// The configuration file to read in place of the default one. Without a
        /// configuration file, the built-in settings apply.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
    },
}

fn parse_input_device(name: &str) -> Result<InputDeviceName, InputDeviceNameError> {
    InputDeviceName::new(name)
}

/// The controller to follow: the option's, else the configuration's, else
/// the first controller.
fn input_choice(option: Option<InputDeviceName>, config: &Config) -> DeviceChoice {
    let name = option.or_else(|| config.input.input_device.clone());
    InputPick::of(name.as_ref().map(InputDeviceName::as_str)).choice()
}

/// The video options that the command line gives.
#[derive(Debug, Default)]
struct Overrides {
    decoder: Option<String>,
    renderer: Option<String>,
    present_mode: Option<PresentModeArg>,
}

/// The decoder, the renderer, the present mode and the recordings folder:
/// each from the command line, else the configuration file, else the
/// default.
fn video_options(overrides: Overrides, config: &Config) -> PlayOptions {
    let video = &config.video;
    PlayOptions {
        decoder: overrides
            .decoder
            .or_else(|| video.decoder.as_ref().map(|name| name.as_str().to_owned())),
        renderer: overrides
            .renderer
            .or_else(|| video.renderer.as_ref().map(|name| name.as_str().to_owned())),
        present_mode: overrides
            .present_mode
            .map(PresentMode::from)
            .or_else(|| video.present_mode.map(PresentMode::from))
            .unwrap_or_default(),
        recordings_folder: config
            .recording
            .folder
            .as_ref()
            .map(|folder| folder.path().to_owned()),
        keys: config.keys.bindings(),
        button_maps: config.buttons.maps(),
        ..PlayOptions::default()
    }
}

/// The values of `--present-mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PresentModeArg {
    /// The newest picture at the next refresh, without tearing, where the
    /// driver allows; otherwise vsync.
    NoTearing,
    /// Every picture in turn, one for each refresh.
    Vsync,
    /// The newest picture at the next refresh; an older one is dropped.
    Mailbox,
    /// At once. The picture can tear.
    Immediate,
}

impl From<PresentModeArg> for PresentMode {
    fn from(arg: PresentModeArg) -> Self {
        match arg {
            PresentModeArg::NoTearing => PresentMode::NoTearing,
            PresentModeArg::Vsync => PresentMode::Vsync,
            PresentModeArg::Mailbox => PresentMode::Mailbox,
            PresentModeArg::Immediate => PresentMode::Immediate,
        }
    }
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
    /// The recording failed.
    #[error(transparent)]
    Record(#[from] RecordError),
    /// The video file could not be created.
    #[error("the video file could not be created; it must not exist yet")]
    VideoFile(#[source] io::Error),
    /// The folder for the captured replies could not be created.
    #[error("the folder for the captured replies could not be created; it must not exist yet")]
    CaptureFolder(#[source] io::Error),
    /// A captured reply could not be saved.
    #[error("a captured reply could not be saved")]
    Capture(#[source] io::Error),
    /// The window failed.
    #[error(transparent)]
    Play(#[from] PlayError),
    /// The gamepads could not be read.
    #[error(transparent)]
    Gamepads(#[from] GamepadError),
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
    logging::init(cli.verbose);
    let result = match cli.command {
        Some(Command::SignIn { config }) => run_sign_in(config.as_deref()),
        Some(Command::SignOut) => run_sign_out(),
        Some(Command::Controllers) => run_controllers(),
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
        Some(Command::Record {
            output,
            console,
            seconds,
            timeout,
            capture,
            config,
        }) => run_record(
            &output,
            capture.as_deref(),
            &RecordOptions {
                console: console.as_deref(),
                ask_console: Some(&console_prompt::ask_in_terminal),
                timeout: Duration::from_secs(timeout),
                duration: Duration::from_secs(seconds),
                keepalive_interval: KEEPALIVE_INTERVAL,
                keyframe_interval: KEYFRAME_INTERVAL,
                console_messages: None,
            },
            config.as_deref(),
        ),
        Some(Command::Play {
            console,
            timeout,
            decoder,
            renderer,
            present_mode,
            input_device,
            config,
        }) => load_config(config.as_deref()).and_then(|config| {
            let input = input_choice(input_device, &config);
            play::play(
                PlayOptions {
                    console,
                    timeout: Duration::from_secs(timeout),
                    input,
                    ..video_options(
                        Overrides {
                            decoder,
                            renderer,
                            present_mode,
                        },
                        &config,
                    )
                },
                Box::new(move || {
                    let (manager, client, runtime) = start_signed_in_with(config)?;
                    Ok(SignedIn {
                        manager,
                        client,
                        runtime,
                    })
                }),
            )
            .map_err(CliError::from)
        }),
        None => run_ui(),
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

fn load_config(config_path: Option<&Path>) -> Result<Config, CliError> {
    Ok(match config_path {
        // A file that the user named must exist.
        Some(path) => config::load(path)?,
        None => config::load_default()?,
    })
}

fn start(config_path: Option<&Path>) -> Result<Start, CliError> {
    start_with(load_config(config_path)?)
}

fn start_with(config: Config) -> Result<Start, CliError> {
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
            Some(&console_prompt::ask_in_terminal),
            timeout,
            tokio::time::sleep,
            Instant::now,
            &mut io::stdout().lock(),
        )
        .await?;
        Ok(())
    })
}

fn run_record(
    output: &Path,
    capture: Option<&Path>,
    options: &RecordOptions<'_>,
    config_path: Option<&Path>,
) -> Result<(), CliError> {
    // Created before anything else, so that a path that cannot be written
    // costs no session. An existing file is never overwritten.
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .map_err(CliError::VideoFile)?;
    let mut frames = BufWriter::new(file);

    let capture = match capture.map(Capture::create).transpose() {
        Ok(capture) => capture,
        Err(error) => {
            // The video file is this run's own and is empty.
            drop(frames);
            let _ = fs::remove_file(output);
            return Err(CliError::CaptureFolder(error));
        }
    };

    let result = start_signed_in(config_path).and_then(|(manager, client, runtime)| {
        let client = match &capture {
            Some(capture) => client.with_reply_capture(capture.sink()),
            None => client,
        };
        let save_message = capture
            .as_ref()
            .map(|capture| |message: &[u8]| capture.save_message(message));
        let options = RecordOptions {
            console_messages: save_message.as_ref().map(|save| save as &dyn Fn(&[u8])),
            ..*options
        };
        runtime.block_on(async {
            stored_sign_in::use_stored_sign_in(&manager).await?;
            let mut transport = WebRtcTransport::new()
                .await
                .map_err(RecordError::Transport)?;
            record::run_record(
                &client,
                &mut transport,
                &options,
                &mut frames,
                &mut io::stdout().lock(),
            )
            .await?;
            Ok(())
        })
    });

    let size = frames
        .into_inner()
        .map_err(io::IntoInnerError::into_error)
        .and_then(|file| file.metadata())
        .map(|metadata| metadata.len());
    let mut out = io::stdout().lock();
    match (&result, size) {
        (Ok(()), Err(error)) => return Err(RecordError::Frames(error).into()),
        (Ok(()), Ok(_)) => writeln!(out, "The video is in {}.", output.display())?,
        // The file is this run's own and holds nothing, so it is removed;
        // the next run with the same path would refuse it.
        (Err(_), Ok(0)) => {
            let _ = fs::remove_file(output);
        }
        (Err(_), Ok(_)) => writeln!(
            out,
            "The video before the failure is in {}.",
            output.display()
        )?,
        (Err(_), Err(_)) => {}
    }
    if let Some(capture) = capture {
        let folder = capture.folder().display().to_string();
        match capture.finish() {
            Ok(saved) if saved.files == 0 => {
                writeln!(out, "Nothing was captured. The folder {folder} is empty.")?;
            }
            Ok(saved) => {
                writeln!(
                    out,
                    "Files captured: {}, in {folder}. They hold network addresses and can name what the console is running. Keep them private.",
                    saved.files
                )?;
                if saved.messages_left_out > 0 {
                    writeln!(
                        out,
                        "Console messages not saved, beyond the limit of one run: {}.",
                        saved.messages_left_out
                    )?;
                }
            }
            // A recording that failed is the error to report.
            Err(error) if result.is_ok() => return Err(CliError::Capture(error)),
            Err(_) => {}
        }
    }
    result
}

/// What a subcommand that needs the stored sign-in starts from.
fn start_signed_in(
    config_path: Option<&Path>,
) -> Result<(Arc<TokenManager>, SignallingClient, Runtime), CliError> {
    start_signed_in_with(load_config(config_path)?)
}

fn start_signed_in_with(
    config: Config,
) -> Result<(Arc<TokenManager>, SignallingClient, Runtime), CliError> {
    let Start {
        client,
        store,
        runtime,
    } = start_with(config)?;
    let manager = Arc::new(TokenManager::new(
        client,
        store.store,
        Arc::new(SystemTime::now),
    ));
    let client = SignallingClient::new(Arc::clone(&manager))
        .map_err(|error| CliError::Setup(Box::new(error)))?;
    Ok((manager, client, runtime))
}

/// Opens the UI with the default configuration file, or the built-in
/// settings without one.
fn run_ui() -> Result<(), CliError> {
    let config = load_config(None)?;
    let options = PlayOptions {
        timeout: Duration::from_secs(DEFAULT_SESSION_TIMEOUT_SECS),
        input: input_choice(None, &config),
        ..video_options(Overrides::default(), &config)
    };
    play::open_ui(
        options,
        Box::new(move || {
            let (manager, client, runtime) = start_signed_in_with(config)?;
            Ok(SignedIn {
                manager,
                client,
                runtime,
            })
        }),
    )
    .map_err(CliError::from)
}

fn run_controllers() -> Result<(), CliError> {
    let names = controller_names()?;
    controllers::list_controllers(&names, &mut io::stdout().lock())?;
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

    /// A whole path on this platform, as text that needs no escaping in TOML.
    const CLIPS: &str = if cfg!(windows) {
        "C:/data/clips"
    } else {
        "/data/clips"
    };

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
    fn play_takes_a_decoder_a_renderer_and_a_present_mode() {
        let cli = Cli::try_parse_from([
            "seriousx",
            "play",
            "--decoder",
            "test-pattern",
            "--renderer=wgpu",
            "--present-mode",
            "immediate",
        ])
        .unwrap();

        assert_eq!(
            cli.command,
            Some(Command::Play {
                console: None,
                timeout: DEFAULT_SESSION_TIMEOUT_SECS,
                decoder: Some("test-pattern".to_owned()),
                renderer: Some("wgpu".to_owned()),
                present_mode: Some(PresentModeArg::Immediate),
                input_device: None,
                config: None,
            })
        );
    }

    #[test]
    fn play_takes_a_console_a_timeout_and_a_configuration_path() {
        let cli = Cli::try_parse_from([
            "seriousx",
            "play",
            "--console",
            "Some console",
            "--timeout",
            "90",
            "--config",
            "some.toml",
        ])
        .unwrap();

        assert_eq!(
            cli.command,
            Some(Command::Play {
                console: Some("Some console".to_owned()),
                timeout: 90,
                decoder: None,
                renderer: None,
                present_mode: None,
                input_device: None,
                config: Some(PathBuf::from("some.toml")),
            })
        );
    }

    #[test]
    fn play_has_no_tearing_and_no_override_by_default() {
        let cli = Cli::try_parse_from(["seriousx", "play"]).unwrap();

        assert_eq!(
            cli.command,
            Some(Command::Play {
                console: None,
                timeout: DEFAULT_SESSION_TIMEOUT_SECS,
                decoder: None,
                renderer: None,
                present_mode: None,
                input_device: None,
                config: None,
            })
        );
        assert_eq!(
            PresentMode::from(PresentModeArg::NoTearing),
            PresentMode::default()
        );
    }

    #[test]
    fn play_takes_an_input_device() {
        let cli = Cli::try_parse_from(["seriousx", "play", "--input-device", "Generic X-Box pad"])
            .unwrap();

        let Some(Command::Play { input_device, .. }) = cli.command else {
            panic!("not play: {:?}", cli.command);
        };
        assert_eq!(
            input_device.as_ref().map(InputDeviceName::as_str),
            Some("Generic X-Box pad")
        );
    }

    #[test]
    fn play_refuses_an_empty_or_too_long_input_device() {
        let too_long = "x".repeat(257);
        for name in ["", too_long.as_str()] {
            assert!(
                Cli::try_parse_from(["seriousx", "play", "--input-device", name]).is_err(),
                "{} bytes",
                name.len()
            );
        }
    }

    #[test]
    fn the_input_device_option_replaces_the_configuration() {
        let mut config = Config::default();
        config.input.input_device = Some(InputDeviceName::new("From the file").unwrap());

        assert_eq!(
            input_choice(
                Some(InputDeviceName::new("From the option").unwrap()),
                &config
            ),
            DeviceChoice::Named("From the option".to_owned())
        );
        assert_eq!(
            input_choice(None, &config),
            DeviceChoice::Named("From the file".to_owned())
        );
        assert_eq!(
            input_choice(None, &Config::default()),
            DeviceChoice::FirstController
        );
    }

    #[test]
    fn keyboard_and_mouse_are_chosen_by_their_name_alone() {
        let mut config = Config::default();
        config.input.input_device = Some(InputDeviceName::new("keyboard and mouse").unwrap());

        assert_eq!(input_choice(None, &config), DeviceChoice::KeyboardMouse);
        assert_eq!(
            input_choice(
                Some(InputDeviceName::new("keyboard and mouse").unwrap()),
                &Config::default()
            ),
            DeviceChoice::KeyboardMouse
        );
        assert_eq!(
            input_choice(
                Some(InputDeviceName::new("Keyboard and mouse").unwrap()),
                &Config::default()
            ),
            DeviceChoice::Named("Keyboard and mouse".to_owned())
        );
    }

    #[test]
    fn play_refuses_an_unknown_present_mode() {
        assert!(Cli::try_parse_from(["seriousx", "play", "--present-mode", "fast"]).is_err());
    }

    #[test]
    fn controllers_takes_no_option() {
        let cli = Cli::try_parse_from(["seriousx", "controllers"]).unwrap();

        assert_eq!(cli.command, Some(Command::Controllers));
        assert!(Cli::try_parse_from(["seriousx", "controllers", "--config", "some.toml"]).is_err());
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
    fn record_writes_ten_seconds_by_default_and_needs_an_output_path() {
        let cli = Cli::try_parse_from(["seriousx", "record", "--output", "screen.h264"]).unwrap();

        assert!(!cli.verbose);
        assert_eq!(
            cli.command,
            Some(Command::Record {
                output: PathBuf::from("screen.h264"),
                console: None,
                seconds: 10,
                timeout: 60,
                capture: None,
                config: None
            })
        );
        let error = Cli::try_parse_from(["seriousx", "record"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);
    }

    #[test]
    fn record_takes_a_folder_for_the_captured_replies() {
        let cli = Cli::try_parse_from([
            "seriousx",
            "record",
            "--output",
            "a.h264",
            "--capture",
            "captures",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Some(Command::Record { capture: Some(folder), .. }) if folder == Path::new("captures")
        ));
    }

    #[test]
    fn a_recording_time_outside_its_limits_is_a_usage_error() {
        for seconds in ["0", "3601", "long"] {
            let error = Cli::try_parse_from([
                "seriousx",
                "record",
                "--output",
                "a.h264",
                "--seconds",
                seconds,
            ])
            .unwrap_err();

            assert_eq!(error.kind(), ErrorKind::ValueValidation, "{seconds}");
        }
    }

    #[test]
    fn verbose_is_accepted_before_and_after_the_subcommand() {
        for arguments in [
            ["seriousx", "--verbose", "consoles"],
            ["seriousx", "consoles", "--verbose"],
        ] {
            assert!(Cli::try_parse_from(arguments).unwrap().verbose);
        }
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
    fn help_is_still_printed_with_the_option() {
        let error = Cli::try_parse_from(["seriousx", "--help"]).unwrap_err();

        assert_eq!(error.kind(), clap::error::ErrorKind::DisplayHelp);
        assert!(
            error
                .to_string()
                .contains("Without a command, the window of the UI opens.")
        );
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

    fn config_from(text: &str) -> Config {
        toml_edit::de::from_str(text).unwrap()
    }

    #[test]
    fn the_file_gives_the_video_options_and_the_recordings_folder() {
        let config = config_from(&format!(
            "[video]\ndecoder = \"gpu-video\"\nrenderer = \"wgpu\"\npresent_mode = \"vsync\"\n[recording]\nfolder = \"{CLIPS}\"\n"
        ));

        let options = video_options(Overrides::default(), &config);

        assert_eq!(options.decoder.as_deref(), Some("gpu-video"));
        assert_eq!(options.renderer.as_deref(), Some("wgpu"));
        assert_eq!(options.present_mode, PresentMode::Vsync);
        assert_eq!(options.recordings_folder, Some(PathBuf::from(CLIPS)));
    }

    #[test]
    fn the_command_line_replaces_the_files_video_options() {
        let config = config_from("[video]\ndecoder = \"gpu-video\"\npresent_mode = \"vsync\"\n");

        let options = video_options(
            Overrides {
                decoder: Some("test-pattern".to_owned()),
                renderer: Some("wgpu".to_owned()),
                present_mode: Some(PresentModeArg::Immediate),
            },
            &config,
        );

        assert_eq!(options.decoder.as_deref(), Some("test-pattern"));
        assert_eq!(options.renderer.as_deref(), Some("wgpu"));
        assert_eq!(options.present_mode, PresentMode::Immediate);
    }

    #[test]
    fn without_either_the_defaults_apply() {
        let options = video_options(Overrides::default(), &Config::default());

        assert_eq!(options.decoder, None);
        assert_eq!(options.renderer, None);
        assert_eq!(options.present_mode, PresentMode::NoTearing);
        assert_eq!(options.recordings_folder, None);
    }
}
