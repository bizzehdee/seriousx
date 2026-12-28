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

use std::ffi::OsString;

use seriousx_auth::{AuthClient, AuthError, CredentialStore, Endpoints, StoreError, TokenManager};
use seriousx_core::PresentMode;
use seriousx_input::{DeviceChoice, GamepadError, controller_names};
use seriousx_signalling::{KEEPALIVE_INTERVAL, SignallingClient};
use seriousx_transport::{KEYFRAME_INTERVAL, ReceiveBuffer, WebRtcTransport};
use tokio::runtime::Runtime;

use crate::settings_screen::InputPick;
use crate::{
    accounts::{Accounts, AccountsError},
    args::{self, ArgsError, CommandSpec, ErrorKind, Matches, OptSpec, ProgramSpec},
    capture::Capture,
    cloud_library::{self, CloudLibrary, CloudLibraryError},
    config::{
        self, CLOUD_REGION_RULE, CatchUpSetting, CloudRegion, Config, ConfigError, InputDeviceName,
        RelayPort, ReplaySeconds, ResolutionSetting, ScalingFilterSetting,
    },
    console_prompt,
    consoles::{self, ConsolesError},
    controllers,
    library::{self, Library, LibraryError},
    logging,
    play::{self, PlayError, PlayOptions, SignedIn},
    record::{self, RecordError, RecordOptions},
    session::{self, SessionError},
    sign_in::{self, SignInError},
    sign_out::{self, SignOutError},
    startup_error,
    store::{self, OpenedStore},
    stored_sign_in::{self, StoredSignInError},
    text::{self, Language},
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
#[derive(Debug)]
pub struct Cli {
    /// Write the client's progress messages to standard error.
    pub verbose: bool,
    /// The command to run. Without one, the UI opens.
    pub command: Option<Command>,
}

/// The subcommands of the binary. Each one's help and options are in
/// [`PROGRAM`], which the parser and the help both read.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    SignIn {
        add: bool,
        capture: Option<PathBuf>,
        config: Option<PathBuf>,
    },
    SignOut,
    Accounts {
        chosen: Option<String>,
    },
    Controllers,
    Consoles {
        config: Option<PathBuf>,
    },
    Library {
        console: Option<String>,
        config: Option<PathBuf>,
    },
    Cloud {
        region: Option<CloudRegion>,
        config: Option<PathBuf>,
    },
    Session {
        console: Option<String>,
        timeout: u64,
        config: Option<PathBuf>,
    },
    Record {
        output: PathBuf,
        console: Option<String>,
        seconds: u64,
        timeout: u64,
        capture: Option<PathBuf>,
        max_resolution: Option<ResolutionSetting>,
        config: Option<PathBuf>,
    },
    Play {
        console: Option<String>,
        game: Option<String>,
        cloud: Option<String>,
        cloud_region: Option<CloudRegion>,
        timeout: u64,
        decoder: Option<String>,
        renderer: Option<String>,
        present_mode: Option<PresentModeArg>,
        input_device: Option<InputDeviceName>,
        max_resolution: Option<ResolutionSetting>,
        scaling_filter: Option<ScalingFilterSetting>,
        audio_catch_up: Option<CatchUpSetting>,
        receive_buffer: Option<ReceiveBuffer>,
        relay: Option<RelayPort>,
        replay: Option<ReplaySeconds>,
        force_decoder_error: Option<u64>,
        measure_input_delay: bool,
        measure: bool,
        config: Option<PathBuf>,
    },
}

const CLOUD_REGION: OptSpec = OptSpec {
    name: "cloud-region",
    value: Some("NAME"),
    help: "The region of the Xbox Cloud Gaming servers, by Azure's name for it, such as `uksouth`, or empty for Microsoft's choice. Replaces `region` of `[cloud]` in the configuration file. A region that the service does not offer gives its default.",
    default: None,
    values: &[],
    required: false,
    hidden: false,
};

const CONFIG: OptSpec = OptSpec {
    name: "config",
    value: Some("PATH"),
    help: "The configuration file to read in place of the default one. Without a configuration file, the built-in settings apply.",
    default: None,
    values: &[],
    required: false,
    hidden: false,
};

const CONSOLE: OptSpec = OptSpec {
    name: "console",
    value: Some("NAME_OR_ID"),
    help: "The console: its name or its server ID, as `consoles` prints them. Not needed when the account has one console.",
    default: None,
    values: &[],
    required: false,
    hidden: false,
};

/// `--timeout` of `record` and `play`, which also bounds each answer of
/// the console.
const CONNECT_TIMEOUT: OptSpec = OptSpec {
    name: "timeout",
    value: Some("SECONDS"),
    help: "How many seconds to wait for the session to be ready, and for each answer of the console while connecting.",
    default: Some("60"),
    values: &[],
    required: false,
    hidden: false,
};

/// `--max-resolution` of `record` and `play`.
const MAX_RESOLUTION: OptSpec = OptSpec {
    name: "max-resolution",
    value: Some("LEVEL"),
    help: "The highest stream resolution to ask the service for. Replaces `max_resolution` of the configuration file. Without either, full.",
    default: None,
    values: &[
        ("full", "The console's own output size"),
        ("reduced", "720p"),
    ],
    required: false,
    hidden: false,
};

/// `--scaling-filter` of `play`.
const SCALING_FILTER: OptSpec = OptSpec {
    name: "scaling-filter",
    value: Some("FILTER"),
    help: "How the picture is scaled to the window. Replaces `scaling_filter` of the configuration file. Without either, bilinear.",
    default: None,
    values: &[
        ("bilinear", "The GPU's bilinear filtering"),
        ("catmull-rom", "Catmull-Rom's bicubic filter"),
        (
            "fsr1",
            "AMD's FSR 1 when the picture is enlarged; Catmull-Rom when it is shrunk",
        ),
        ("fsr1-sharpened", "As fsr1, sharpened after enlarging"),
        ("lanczos3", "Lanczos with three lobes"),
        (
            "nis",
            "NVIDIA Image Scaling when the picture is enlarged; Catmull-Rom when it is shrunk",
        ),
        ("nis-sharpened", "As nis, sharpened"),
    ],
    required: false,
    hidden: false,
};

/// `--force-decoder-error` of `play`: for the recovery test (T97, T101), so
/// left out of the help.
const FORCE_DECODER_ERROR: OptSpec = OptSpec {
    name: "force-decoder-error",
    value: Some("SECONDS"),
    help: "Make the decoder fail every SECONDS (5 to 3600), from the first picture, to test recovery.",
    default: None,
    values: &[],
    required: false,
    hidden: true,
};

/// The range of `--force-decoder-error`: below 5 seconds, failures could
/// come faster than recovery.
const FORCE_DECODER_ERROR_SECS: std::ops::RangeInclusive<u64> = 5..=3600;

/// `--measure-input-delay` of `play` (T151).
const MEASURE_INPUT_DELAY: OptSpec = OptSpec {
    name: "measure-input-delay",
    value: None,
    help: "Measure the delay from each press of the A button to its input packet, and write it when each session ends.",
    default: None,
    values: &[],
    required: false,
    hidden: true,
};

/// `--measure` of `play` (T153).
const MEASURE: OptSpec = OptSpec {
    name: "measure",
    value: None,
    help: "Measure each stage's delay, the GPU time of each frame, each thread's processor use, the memory and the start-up time, and write them when each session ends.",
    default: None,
    values: &[],
    required: false,
    hidden: true,
};

/// `--receive-buffer` of `play` (#194).
const RECEIVE_BUFFER: OptSpec = OptSpec {
    name: "receive-buffer",
    value: Some("KIB"),
    help: "The network socket's receive buffer for the stream, in KiB, from 256 to 16384. Replaces `receive_buffer_kib` of the `[network]` table of the configuration file. Without either, 2048. The system may give less: Linux caps it at net.core.rmem_max.",
    default: None,
    values: &[],
    required: false,
    hidden: false,
};

/// `--relay` of `play` (#206).
const RELAY: OptSpec = OptSpec {
    name: "relay",
    value: Some("PORT"),
    help: "Send the game's picture and sound, as they arrive, to udp://127.0.0.1:PORT for OBS Studio's Media Source, from 1024 to 65535. Any program on this computer can read it. Turns on the relay of the `[relay]` table of the configuration file for this run, with this port.",
    default: None,
    values: &[],
    required: false,
    hidden: false,
};

/// `--replay` of `play` (#207).
const REPLAY: OptSpec = OptSpec {
    name: "replay",
    value: Some("SECONDS"),
    help: "Keep the last SECONDS of the game's picture and sound, from 10 to 300, and save them to the recordings folder with the key of saving a replay, F9 by default. Turns on the instant replay of the `[replay]` table of the configuration file for this run, with this length.",
    default: None,
    values: &[],
    required: false,
    hidden: false,
};

/// `--audio-catch-up` of `play`.
const AUDIO_CATCH_UP: OptSpec = OptSpec {
    name: "audio-catch-up",
    value: Some("WAY"),
    help: "How the sound catches up when it falls behind the picture. Replaces `catch_up` of the `[audio]` table of the configuration file. Without either, drop.",
    default: None,
    values: &[
        ("drop", "Drop the late sound at once: a short skip"),
        (
            "speed-up",
            "Play the sound 5 % fast until it is back in sync",
        ),
    ],
    required: false,
    hidden: false,
};

/// The command line: the program's help and options, and each subcommand's.
pub static PROGRAM: ProgramSpec = ProgramSpec {
    help: "SeriousX: a native Xbox Remote Play client.\n\nWithout a command, the window of the UI opens.",
    version: env!("CARGO_PKG_VERSION"),
    global: &[OptSpec {
        name: "verbose",
        value: None,
        help: "Write the client's progress messages to standard error.\n\nThey hold no token, session description or network address.",
        default: None,
        values: &[],
        required: false,
        hidden: false,
    }],
    commands: &[
        CommandSpec {
            name: "sign-in",
            help: "Sign in with a Microsoft account and print when the tokens expire.\n\nUses the stored sign-in when there is one, and stores a new one.",
            options: &[
                OptSpec {
                    name: "add",
                    value: None,
                    help: "Sign in to one more account, which is then in use, and keep the others.",
                    default: None,
                    values: &[],
                    required: false,
                    hidden: false,
                },
                OptSpec {
                    name: "capture",
                    value: Some("FOLDER"),
                    help: "A new folder for the replies of the sign-in services, with every token replaced. It must not exist.\n\nFor recording test fixtures. Run `sign-out` first to capture a sign-in with a code. A reply can still name the account. Keep the folder private.",
                    default: None,
                    values: &[],
                    required: false,
                    // For recording test fixtures only (T97's rule).
                    hidden: true,
                },
                CONFIG,
            ],
        },
        CommandSpec {
            name: "sign-out",
            help: "Delete the stored sign-in of the account in use, and what is kept of it. Needs no configuration file.",
            options: &[],
        },
        CommandSpec {
            name: "accounts",
            help: "List the accounts that are signed in here, with a star at the one in use. The other commands and the window use that one.\n\nNeeds no configuration file and no network.",
            options: &[OptSpec {
                name: "use",
                value: Some("NAME"),
                help: "Use the account with this gamertag from now on.",
                default: None,
                values: &[],
                required: false,
                hidden: false,
            }],
        },
        CommandSpec {
            name: "controllers",
            help: "List the connected controllers by the names that `--input-device` takes.\n\nNeeds no configuration file, no sign-in and no network.",
            options: &[],
        },
        CommandSpec {
            name: "consoles",
            help: "List the consoles on the account.\n\nUses the stored sign-in. Run `sign-in` first.",
            options: &[CONFIG],
        },
        CommandSpec {
            name: "library",
            help: "List the games installed on a console, last played first, with their product IDs.\n\nAsks Xbox Live, and keeps the list and the games' art in the client's state folder for the window's library. The console's remote features must be on. Uses the stored sign-in. Run `sign-in` first.",
            options: &[CONSOLE, CONFIG],
        },
        CommandSpec {
            name: "cloud",
            help: "List the games that the account may play in Xbox Cloud Gaming, last played first and then by name.\n\nAsks Xbox Cloud Gaming, and keeps the list in the client's state folder. Uses the stored sign-in. Run `sign-in` first.",
            options: &[CLOUD_REGION, CONFIG],
        },
        CommandSpec {
            name: "session",
            help: "Start a session on a console, report when it is ready, and stop it.\n\nUses the stored sign-in. Run `sign-in` first.",
            options: &[
                CONSOLE,
                OptSpec {
                    name: "timeout",
                    value: Some("SECONDS"),
                    help: "How many seconds to wait for the session to be ready.",
                    default: Some("60"),
                    values: &[],
                    required: false,
                    hidden: false,
                },
                CONFIG,
            ],
        },
        CommandSpec {
            name: "record",
            help: "Connect to a console and write its video to a file.\n\nThe file is a raw H.264 stream, which `ffplay` plays. It shows what the console screen showed. Uses the stored sign-in. Run `sign-in` first.",
            options: &[
                OptSpec {
                    name: "output",
                    value: Some("PATH"),
                    help: "The file to write. It must not exist.",
                    default: None,
                    values: &[],
                    required: true,
                    hidden: false,
                },
                CONSOLE,
                OptSpec {
                    name: "seconds",
                    value: Some("SECONDS"),
                    help: "How many seconds of video to write.",
                    default: Some("10"),
                    values: &[],
                    required: false,
                    hidden: false,
                },
                CONNECT_TIMEOUT,
                OptSpec {
                    name: "capture",
                    value: Some("FOLDER"),
                    help: "A new folder for what the console sends besides video: its session description and network addresses while connecting, and each message on the message channel. It must not exist.\n\nFor recording test fixtures. The files hold network addresses and can name what the console is running. Keep the folder private.",
                    default: None,
                    values: &[],
                    required: false,
                    // For recording test fixtures only (T97's rule).
                    hidden: true,
                },
                MAX_RESOLUTION,
                CONFIG,
            ],
        },
        CommandSpec {
            name: "play",
            help: "Open a window that shows the video of a console.\n\nUses the stored sign-in. Run `sign-in` first. Closing the window ends the session. With `--decoder=test-pattern` it shows the test pattern and needs no sign-in and no console.",
            options: &[
                CONSOLE,
                OptSpec {
                    name: "game",
                    value: Some("NAME_OR_ID"),
                    help: "A game installed on the console, by its name or its product ID as `library` prints them, to start once connected. The console's remote features must be on.",
                    default: None,
                    values: &[],
                    required: false,
                    hidden: false,
                },
                OptSpec {
                    name: "cloud",
                    value: Some("NAME_OR_ID"),
                    help: "A game to play in Xbox Cloud Gaming in place of a console, by its name as `cloud` prints it or its product ID. It uses the account's cloud playtime. Cannot be used with `--console` or `--game`.",
                    default: None,
                    values: &[],
                    required: false,
                    hidden: false,
                },
                CLOUD_REGION,
                CONNECT_TIMEOUT,
                OptSpec {
                    name: "decoder",
                    value: Some("NAME"),
                    help: "The only decoder to try, by name. Replaces `decoder` of the configuration file. Without either, the client selects one.",
                    default: None,
                    values: &[],
                    required: false,
                    hidden: false,
                },
                OptSpec {
                    name: "renderer",
                    value: Some("NAME"),
                    help: "The only renderer to try, by name. Replaces `renderer` of the configuration file. Without either, the client selects one.",
                    default: None,
                    values: &[],
                    required: false,
                    hidden: false,
                },
                OptSpec {
                    name: "present-mode",
                    value: Some("MODE"),
                    help: "How finished pictures reach the display. Replaces `present_mode` of the configuration file. Without either, no-tearing.",
                    default: None,
                    values: &[
                        (
                            "no-tearing",
                            "The newest picture at the next refresh, without tearing, where the driver allows; otherwise vsync",
                        ),
                        ("vsync", "Every picture in turn, one for each refresh"),
                        (
                            "mailbox",
                            "The newest picture at the next refresh; an older one is dropped",
                        ),
                        ("immediate", "At once. The picture can tear"),
                    ],
                    required: false,
                    hidden: false,
                },
                SCALING_FILTER,
                AUDIO_CATCH_UP,
                RECEIVE_BUFFER,
                RELAY,
                REPLAY,
                FORCE_DECODER_ERROR,
                MEASURE_INPUT_DELAY,
                MEASURE,
                OptSpec {
                    name: "input-device",
                    value: Some("NAME"),
                    help: "The controller to follow, by its name as `controllers` prints it, \"keyboard and mouse\" to send the window's keyboard and mouse, or \"virtual pad\" to send them as a controller. Replaces `input_device` of the configuration file. Without either, the first controller is followed.",
                    default: None,
                    values: &[],
                    required: false,
                    hidden: false,
                },
                MAX_RESOLUTION,
                CONFIG,
            ],
        },
    ],
};

impl Cli {
    /// The process's command line; prints the help, the version or the
    /// usage error and ends the process when it is not one to run.
    pub fn parse() -> Self {
        Self::try_parse_from(std::env::args_os()).unwrap_or_else(|error| error.exit())
    }

    /// Reads `arguments`, whose first item is the program's path.
    pub fn try_parse_from<I, T>(arguments: I) -> Result<Self, ArgsError>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString>,
    {
        let matches = args::parse(&PROGRAM, arguments)?;
        let command = match matches.command {
            None => None,
            Some(spec) => Some(command_of(spec, &matches)?),
        };
        Ok(Self {
            verbose: matches.flag("verbose"),
            command,
        })
    }
}

/// The typed subcommand that `matches` gives for `spec`.
fn command_of(spec: &'static CommandSpec, matches: &Matches) -> Result<Command, ArgsError> {
    let values = Values { spec, matches };
    Ok(match spec.name {
        "sign-in" => Command::SignIn {
            add: values.matches.has("add"),
            capture: values.path("capture"),
            config: values.path("config"),
        },
        "sign-out" => Command::SignOut,
        "accounts" => Command::Accounts {
            chosen: values.text("use")?,
        },
        "controllers" => Command::Controllers,
        "consoles" => Command::Consoles {
            config: values.path("config"),
        },
        "library" => Command::Library {
            console: values.text("console")?,
            config: values.path("config"),
        },
        "cloud" => Command::Cloud {
            region: values.cloud_region()?,
            config: values.path("config"),
        },
        "session" => Command::Session {
            console: values.text("console")?,
            timeout: values.seconds(
                "timeout",
                DEFAULT_SESSION_TIMEOUT_SECS,
                MAX_SESSION_TIMEOUT_SECS,
            )?,
            config: values.path("config"),
        },
        "record" => Command::Record {
            output: values.path("output").unwrap_or_default(),
            console: values.text("console")?,
            seconds: values.seconds("seconds", DEFAULT_RECORD_SECS, MAX_RECORD_SECS)?,
            timeout: values.seconds(
                "timeout",
                DEFAULT_SESSION_TIMEOUT_SECS,
                MAX_SESSION_TIMEOUT_SECS,
            )?,
            capture: values.path("capture"),
            max_resolution: values.max_resolution()?,
            config: values.path("config"),
        },
        "play" => Command::Play {
            console: values.text("console")?,
            game: values.text("game")?,
            cloud: values.cloud()?,
            cloud_region: values.cloud_region_of_play()?,
            timeout: values.seconds(
                "timeout",
                DEFAULT_SESSION_TIMEOUT_SECS,
                MAX_SESSION_TIMEOUT_SECS,
            )?,
            decoder: values.text("decoder")?,
            renderer: values.text("renderer")?,
            present_mode: values.present_mode()?,
            input_device: values.input_device()?,
            max_resolution: values.max_resolution()?,
            scaling_filter: values.scaling_filter()?,
            audio_catch_up: values.audio_catch_up()?,
            receive_buffer: values.receive_buffer()?,
            relay: values.relay()?,
            replay: values.replay()?,
            force_decoder_error: values.force_decoder_error()?,
            measure_input_delay: values.matches.has("measure-input-delay"),
            measure: values.matches.has("measure"),
            config: values.path("config"),
        },
        other => unreachable!("the subcommand {other} is in the table but not here"),
    })
}

/// The values of one subcommand's options, read into their types.
struct Values<'a> {
    spec: &'static CommandSpec,
    matches: &'a Matches,
}

impl Values<'_> {
    fn path(&self, name: &str) -> Option<PathBuf> {
        self.matches.value(name).map(PathBuf::from)
    }

    fn text(&self, name: &str) -> Result<Option<String>, ArgsError> {
        self.matches
            .value(name)
            .map(|value| {
                value.to_str().map(str::to_owned).ok_or_else(|| {
                    self.invalid(
                        ErrorKind::ValueValidation,
                        name,
                        &value.to_string_lossy(),
                        "it is not valid UTF-8",
                    )
                })
            })
            .transpose()
    }

    /// The cloud game, which is played on no console (#236).
    fn cloud(&self) -> Result<Option<String>, ArgsError> {
        let cloud = self.text("cloud")?;
        for other in ["console", "game"] {
            if cloud.is_some() && self.matches.has(other) {
                return Err(ArgsError::usage(
                    ErrorKind::ArgumentConflict,
                    &format!("the argument '--cloud' cannot be used with '--{other}'"),
                    Some(self.spec),
                ));
            }
        }
        Ok(cloud)
    }

    fn cloud_region(&self) -> Result<Option<CloudRegion>, ArgsError> {
        self.text("cloud-region")?
            .map(|name| {
                CloudRegion::new(&name).ok_or_else(|| {
                    let kind = ErrorKind::ValueValidation;
                    self.invalid(kind, "cloud-region", &name, CLOUD_REGION_RULE)
                })
            })
            .transpose()
    }

    /// A console has no region to choose, so `play` takes one only with a
    /// cloud game.
    fn cloud_region_of_play(&self) -> Result<Option<CloudRegion>, ArgsError> {
        let region = self.cloud_region()?;
        if region.is_some() && !self.matches.has("cloud") {
            return Err(ArgsError::usage(
                ErrorKind::MissingRequiredArgument,
                "the argument '--cloud-region' needs '--cloud'",
                Some(self.spec),
            ));
        }
        Ok(region)
    }

    /// A number of seconds from 1 to `max`, else `default`.
    fn seconds(&self, name: &str, default: u64, max: u64) -> Result<u64, ArgsError> {
        let Some(text) = self.text(name)? else {
            return Ok(default);
        };
        match text.parse::<u64>() {
            Ok(seconds) if (1..=max).contains(&seconds) => Ok(seconds),
            Ok(seconds) => Err(self.invalid(
                ErrorKind::ValueValidation,
                name,
                &text,
                &format!("{seconds} is not in 1..={max}"),
            )),
            Err(error) => {
                Err(self.invalid(ErrorKind::ValueValidation, name, &text, &error.to_string()))
            }
        }
    }

    fn present_mode(&self) -> Result<Option<PresentModeArg>, ArgsError> {
        let Some(text) = self.text("present-mode")? else {
            return Ok(None);
        };
        let mode = match text.as_str() {
            "no-tearing" => PresentModeArg::NoTearing,
            "vsync" => PresentModeArg::Vsync,
            "mailbox" => PresentModeArg::Mailbox,
            "immediate" => PresentModeArg::Immediate,
            _ => {
                return Err(self.invalid(
                    ErrorKind::InvalidValue,
                    "present-mode",
                    &text,
                    "the possible values are no-tearing, vsync, mailbox and immediate",
                ));
            }
        };
        Ok(Some(mode))
    }

    fn max_resolution(&self) -> Result<Option<ResolutionSetting>, ArgsError> {
        self.text("max-resolution")?
            .map(|text| {
                ResolutionSetting::from_name(&text).ok_or_else(|| {
                    self.invalid(
                        ErrorKind::InvalidValue,
                        "max-resolution",
                        &text,
                        "the possible values are full and reduced",
                    )
                })
            })
            .transpose()
    }

    fn force_decoder_error(&self) -> Result<Option<u64>, ArgsError> {
        let Some(text) = self.text("force-decoder-error")? else {
            return Ok(None);
        };
        match text.parse::<u64>() {
            Ok(seconds) if FORCE_DECODER_ERROR_SECS.contains(&seconds) => Ok(Some(seconds)),
            _ => Err(self.invalid(
                ErrorKind::ValueValidation,
                "force-decoder-error",
                &text,
                "give a whole number of seconds from 5 to 3600",
            )),
        }
    }

    fn relay(&self) -> Result<Option<RelayPort>, ArgsError> {
        let Some(text) = self.text("relay")? else {
            return Ok(None);
        };
        text.parse::<u16>()
            .ok()
            .and_then(RelayPort::new)
            .map(Some)
            .ok_or_else(|| {
                self.invalid(
                    ErrorKind::ValueValidation,
                    "relay",
                    &text,
                    "give a port from 1024 to 65535",
                )
            })
    }

    fn replay(&self) -> Result<Option<ReplaySeconds>, ArgsError> {
        let Some(text) = self.text("replay")? else {
            return Ok(None);
        };
        text.parse::<u16>()
            .ok()
            .and_then(ReplaySeconds::new)
            .map(Some)
            .ok_or_else(|| {
                self.invalid(
                    ErrorKind::ValueValidation,
                    "replay",
                    &text,
                    "give a whole number of seconds from 10 to 300",
                )
            })
    }

    fn receive_buffer(&self) -> Result<Option<ReceiveBuffer>, ArgsError> {
        let Some(text) = self.text("receive-buffer")? else {
            return Ok(None);
        };
        text.parse::<u32>()
            .ok()
            .and_then(ReceiveBuffer::from_kib)
            .map(Some)
            .ok_or_else(|| {
                self.invalid(
                    ErrorKind::ValueValidation,
                    "receive-buffer",
                    &text,
                    "give a whole number of KiB from 256 to 16384",
                )
            })
    }

    fn audio_catch_up(&self) -> Result<Option<CatchUpSetting>, ArgsError> {
        self.text("audio-catch-up")?
            .map(|text| {
                CatchUpSetting::from_name(&text).ok_or_else(|| {
                    self.invalid(
                        ErrorKind::InvalidValue,
                        "audio-catch-up",
                        &text,
                        "the possible values are drop and speed-up",
                    )
                })
            })
            .transpose()
    }

    fn scaling_filter(&self) -> Result<Option<ScalingFilterSetting>, ArgsError> {
        self.text("scaling-filter")?
            .map(|text| {
                ScalingFilterSetting::from_name(&text).ok_or_else(|| {
                    self.invalid(
                        ErrorKind::InvalidValue,
                        "scaling-filter",
                        &text,
                        "the possible values are bilinear, catmull-rom, fsr1, fsr1-sharpened, lanczos3, nis and nis-sharpened",
                    )
                })
            })
            .transpose()
    }

    fn input_device(&self) -> Result<Option<InputDeviceName>, ArgsError> {
        self.text("input-device")?
            .map(|text| {
                InputDeviceName::new(&text).map_err(|error| {
                    self.invalid(
                        ErrorKind::ValueValidation,
                        "input-device",
                        &text,
                        &error.to_string(),
                    )
                })
            })
            .transpose()
    }

    fn invalid(&self, kind: ErrorKind, name: &str, value: &str, reason: &str) -> ArgsError {
        let value_name = self
            .spec
            .options
            .iter()
            .find(|option| option.name == name)
            .and_then(|option| option.value)
            .unwrap_or("VALUE");
        ArgsError::usage(
            kind,
            &format!("invalid value '{value}' for '--{name} <{value_name}>': {reason}"),
            Some(self.spec),
        )
    }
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
    scaling_filter: Option<ScalingFilterSetting>,
    audio_catch_up: Option<CatchUpSetting>,
    receive_buffer: Option<ReceiveBuffer>,
    relay: Option<RelayPort>,
    replay: Option<ReplaySeconds>,
}

/// The replay's length when the configuration turns the replay on (#207).
fn replay_of(config: &Config) -> Option<ReplaySeconds> {
    config
        .replay
        .enabled
        .then(|| config.replay.seconds.unwrap_or_default())
}

/// The relay's port when the configuration turns the relay on (#206).
fn relay_of(config: &Config) -> Option<RelayPort> {
    config
        .relay
        .enabled
        .then(|| config.relay.port.unwrap_or_default())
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
        scaling_filter: overrides
            .scaling_filter
            .or(video.scaling_filter)
            .unwrap_or_default()
            .into(),
        view_mode: video.view_mode.unwrap_or_default().into(),
        audio_catch_up: overrides
            .audio_catch_up
            .or(config.audio.catch_up)
            .unwrap_or_default()
            .into(),
        receive_buffer: overrides
            .receive_buffer
            .or(config.network.receive_buffer_kib)
            .unwrap_or_default(),
        relay: overrides.relay.or_else(|| relay_of(config)),
        replay: overrides.replay.or_else(|| replay_of(config)),
        recordings_folder: config
            .recording
            .folder
            .as_ref()
            .map(|folder| folder.path().to_owned()),
        screenshots_folder: config
            .screenshot
            .folder
            .as_ref()
            .map(|folder| folder.path().to_owned()),
        end_combination: config.controller.end_session.unwrap_or_default(),
        end_hold: config.controller.end_session_hold.unwrap_or_default(),
        turn_off_after: config.session.turn_off_after,
        volume: config.audio.volume.unwrap_or_default(),
        mute_unfocused: config.audio.mute_unfocused,
        connection_warning_off: !config.session.connection_warning,
        achievement_notice: config.session.achievement_notice,
        language: config.interface.language(),
        keys: config.keys.bindings(),
        profiles: config.profiles.profiles(),
        button_maps: config.buttons.maps(),
        virtual_pad: config.virtual_pad.map(),
        session_start: config.session.start.unwrap_or_default(),
        ..PlayOptions::default()
    }
}

/// The values of `--present-mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// The library failed.
    #[error(transparent)]
    Library(#[from] LibraryError),
    /// The list of cloud games failed.
    #[error(transparent)]
    CloudLibrary(#[from] CloudLibraryError),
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
    /// The list of accounts could not be read or changed.
    #[error(transparent)]
    Accounts(#[from] AccountsError),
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
    // The window's runs, which a launcher may start with no terminal.
    let in_window = matches!(cli.command, None | Some(Command::Play { .. }));
    if in_window {
        // Until the configuration has said which, and when it cannot be read.
        text::show_in(Language::wanted(None));
    }
    let result = match cli.command {
        Some(Command::SignIn {
            add,
            capture,
            config,
        }) => run_sign_in(add, capture.as_deref(), config.as_deref()),
        Some(Command::Accounts { chosen }) => run_accounts(chosen.as_deref()),
        Some(Command::SignOut) => run_sign_out(),
        Some(Command::Controllers) => run_controllers(),
        Some(Command::Consoles { config }) => run_consoles(config.as_deref()),
        Some(Command::Library { console, config }) => {
            run_library(console.as_deref(), config.as_deref())
        }
        Some(Command::Cloud { region, config }) => run_cloud(region, config.as_deref()),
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
            max_resolution,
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
            max_resolution,
        ),
        Some(Command::Play {
            console,
            game,
            cloud,
            cloud_region,
            timeout,
            decoder,
            renderer,
            present_mode,
            input_device,
            max_resolution,
            scaling_filter,
            audio_catch_up,
            receive_buffer,
            relay,
            replay,
            force_decoder_error,
            measure_input_delay,
            measure,
            config,
        }) => load_config(config.as_deref()).and_then(|config| {
            let mut config = config;
            if max_resolution.is_some() {
                config.video.max_resolution = max_resolution;
            }
            if let Some(region) = cloud_region {
                config.cloud.region = region;
            }
            let input = input_choice(input_device, &config);
            play::play(
                PlayOptions {
                    console,
                    game,
                    cloud_game: cloud,
                    timeout: Duration::from_secs(timeout),
                    input,
                    force_decoder_error: force_decoder_error.map(Duration::from_secs),
                    measure_input_delay,
                    measure,
                    ..video_options(
                        Overrides {
                            decoder,
                            renderer,
                            present_mode,
                            scaling_filter,
                            audio_catch_up,
                            receive_buffer,
                            relay,
                            replay,
                        },
                        &config,
                    )
                },
                Box::new(move || Ok(start_window(config)?)),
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
            if in_window {
                startup_error::show(&error);
            }
            ExitCode::FAILURE
        }
    }
}

/// Opens the UI in the Android app (#267), and says why when it cannot run.
#[cfg(target_os = "android")]
pub(crate) fn run_on_phone() {
    logging::init(false);
    text::show_in(Language::wanted(None));
    if let Err(error) = run_ui() {
        tracing::error!(%error, "the app could not run");
        startup_error::show(&error);
    }
}

/// What every subcommand that calls a service starts from.
struct Start {
    accounts: Accounts,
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
    let runtime = new_runtime()?;
    let accounts = Accounts::open();
    let store = store::open_store_for(accounts.current())?;
    Ok(Start {
        accounts,
        client,
        store,
        runtime,
    })
}

fn new_runtime() -> Result<Runtime, CliError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::Setup(Box::new(error)))
}

/// Lists the accounts, after a change to the one named `chosen` (#286).
fn run_accounts(chosen: Option<&str>) -> Result<(), CliError> {
    let mut accounts = Accounts::open();
    if let Some(name) = chosen {
        let id = accounts.named(name)?.id.clone();
        accounts.choose(&id)?;
    }
    accounts.write(&mut io::stdout().lock())?;
    Ok(())
}

fn run_sign_in(
    add: bool,
    capture: Option<&Path>,
    config_path: Option<&Path>,
) -> Result<(), CliError> {
    let capture = capture
        .map(Capture::create)
        .transpose()
        .map_err(CliError::CaptureFolder)?;
    let result = start(config_path).and_then(|start| {
        let Start {
            mut accounts,
            client,
            store,
            runtime,
        } = start;
        let (id, store) = if add {
            let id = accounts.add()?;
            let store = store::open_store_for(&id)?;
            (id, store)
        } else {
            (accounts.current().clone(), store)
        };
        let client = match &capture {
            Some(capture) => client.with_reply_capture(capture.sink()),
            None => client,
        };
        store.write_notice(&mut io::stdout().lock())?;
        let manager = TokenManager::new(client, store.store, Arc::new(SystemTime::now));
        let signed_in = runtime.block_on(async {
            let signed_in = sign_in::sign_in(
                &manager,
                tokio::time::sleep,
                SystemTime::now,
                &mut io::stdout().lock(),
            )
            .await;
            let identity = manager.identity();
            manager.leave().await;
            signed_in.map(|()| identity)
        });
        let kept = signed_in
            .map_err(CliError::from)
            .and_then(|identity| accounts.settle(&id, identity).map_err(CliError::from));
        if kept.is_err() {
            accounts.stop_adding();
        }
        if kept? != id {
            writeln!(
                io::stdout().lock(),
                "The sign-in is for another account than the one asked for, and is kept with that one."
            )?;
        }
        Ok(())
    });
    match capture {
        Some(capture) => report_capture(
            &mut io::stdout().lock(),
            capture,
            result,
            "Every token in them is replaced, but they can name the account.",
        ),
        None => result,
    }
}

fn run_consoles(config_path: Option<&Path>) -> Result<(), CliError> {
    let (manager, client, runtime) = start_signed_in(config_path, None, None)?;
    runtime.block_on(async {
        stored_sign_in::use_stored_sign_in(&manager).await?;
        consoles::list_consoles(&client, &mut io::stdout().lock()).await?;
        Ok(())
    })
}

/// Lists the games of the console `console`, keeps them, and fetches the
/// art they lack (#212).
fn run_library(console: Option<&str>, config_path: Option<&Path>) -> Result<(), CliError> {
    let (manager, client, runtime) = start_signed_in(config_path, None, None)?;
    let folder = account_folder();
    runtime.block_on(async {
        stored_sign_in::use_stored_sign_in(&manager).await?;
        let list = client.consoles().await.map_err(SessionError::Consoles)?;
        let console = session::choose_or_ask(
            &list.consoles,
            console,
            Some(&console_prompt::ask_in_terminal),
        )?;
        let library = Library::new(folder.as_deref())?;
        let token = library::token(&manager).await.map_err(LibraryError::List)?;
        let games = library
            .refresh(&token, console.server_id())
            .await
            .map_err(LibraryError::List)?;
        library::write_games(&games, &mut io::stdout().lock())?;
        library.update_art(&token, &games).await;
        Ok(())
    })
}

/// Where what is kept of the account in use is.
fn account_folder() -> Option<PathBuf> {
    let accounts = Accounts::open();
    accounts.folder_of(accounts.current())
}

/// Lists the account's cloud games and keeps them (#236).
fn run_cloud(region: Option<CloudRegion>, config_path: Option<&Path>) -> Result<(), CliError> {
    let config = load_config(config_path)?;
    let region = region.unwrap_or_else(|| config.cloud.region.clone());
    let (manager, _, runtime) = start_signed_in_with(config, None)?;
    let cloud = cloud_client(&manager, ResolutionSetting::default(), &region)?;
    runtime.block_on(async {
        stored_sign_in::use_stored_sign_in(&manager).await?;
        let mut library = CloudLibrary::new()?;
        if let Some(folder) = account_folder() {
            library = library.in_folder(&folder);
        }
        let games = library.refresh(&cloud).await?;
        cloud_library::write_games(&games, &mut io::stdout().lock())?;
        Ok(())
    })
}

fn run_session(
    console: Option<&str>,
    timeout: Duration,
    config_path: Option<&Path>,
) -> Result<(), CliError> {
    let (manager, client, runtime) = start_signed_in(config_path, None, None)?;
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
    max_resolution: Option<ResolutionSetting>,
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

    let result = load_config(config_path)
        .and_then(|mut config| {
            if max_resolution.is_some() {
                config.video.max_resolution = max_resolution;
            }
            let receive_buffer = config.network.receive_buffer_kib.unwrap_or_default();
            start_signed_in_with(config, capture.as_ref()).map(|started| (started, receive_buffer))
        })
        .and_then(|((manager, client, runtime), receive_buffer)| {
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
                let mut transport = WebRtcTransport::new(receive_buffer)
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
    match capture {
        Some(capture) => report_capture(
            &mut out,
            capture,
            result,
            "They hold network addresses and can name the account and what the console is running.",
        ),
        None => result,
    }
}

/// Prints what `capture` saved, with `warning` on what the files hold, and
/// returns `result`, or the capture's failure when `result` is a success.
fn report_capture(
    out: &mut impl Write,
    capture: Capture,
    result: Result<(), CliError>,
    warning: &str,
) -> Result<(), CliError> {
    let folder = capture.folder().display().to_string();
    match capture.finish() {
        Ok(saved) if saved.files == 0 => {
            writeln!(out, "Nothing was captured. The folder {folder} is empty.")?;
        }
        Ok(saved) => {
            writeln!(
                out,
                "Files captured: {}, in {folder}. {warning} Keep them private.",
                saved.files
            )?;
            if saved.messages_left_out > 0 {
                writeln!(
                    out,
                    "Console messages not saved, beyond the limit of one run: {}.",
                    saved.messages_left_out
                )?;
            }
            if saved.replies_left_out > 0 {
                writeln!(
                    out,
                    "Replies not saved, beyond the limit of one run: {}.",
                    saved.replies_left_out
                )?;
            }
        }
        // A run that failed is the error to report.
        Err(error) if result.is_ok() => return Err(CliError::Capture(error)),
        Err(_) => {}
    }
    result
}

/// What a subcommand that needs the stored sign-in starts from.
fn start_signed_in(
    config_path: Option<&Path>,
    max_resolution: Option<ResolutionSetting>,
    capture: Option<&Capture>,
) -> Result<(Arc<TokenManager>, SignallingClient, Runtime), CliError> {
    let mut config = load_config(config_path)?;
    if max_resolution.is_some() {
        config.video.max_resolution = max_resolution;
    }
    start_signed_in_with(config, capture)
}

/// The token manager, the signalling client and the runtime. With
/// `capture`, the replies of the token chain go to it.
fn start_signed_in_with(
    config: Config,
    capture: Option<&Capture>,
) -> Result<(Arc<TokenManager>, SignallingClient, Runtime), CliError> {
    let resolution = config.video.max_resolution.unwrap_or_default();
    tracing::debug!(
        max_resolution = resolution.name(),
        "the highest stream resolution"
    );
    let Start {
        client,
        store,
        runtime,
        ..
    } = start_with(config)?;
    let client = match capture {
        Some(capture) => client.with_reply_capture(capture.sink()),
        None => client,
    };
    let (manager, client) = clients(client, store.store, resolution)?;
    Ok((manager, client, runtime))
}

/// The token manager of the sign-in in `store`, and the client of the
/// consoles that uses it.
fn clients(
    client: AuthClient,
    store: Box<dyn CredentialStore>,
    resolution: ResolutionSetting,
) -> Result<(Arc<TokenManager>, SignallingClient), CliError> {
    let manager = Arc::new(TokenManager::new(client, store, Arc::new(SystemTime::now)));
    let client = SignallingClient::new(Arc::clone(&manager))
        .map_err(|error| CliError::Setup(Box::new(error)))?
        .with_resolution(resolution.into());
    Ok((manager, client))
}

/// The client of Xbox Cloud Gaming, with the tokens of `manager` (#234).
fn cloud_client(
    manager: &Arc<TokenManager>,
    resolution: ResolutionSetting,
    region: &CloudRegion,
) -> Result<SignallingClient, CliError> {
    Ok(SignallingClient::for_cloud(Arc::clone(manager))
        .map_err(|error| CliError::Setup(Box::new(error)))?
        .with_resolution(resolution.into())
        .with_region(region.name()))
}

/// The accounts, and the clients that the window makes for one of them.
fn start_window(config: Config) -> Result<play::Start, CliError> {
    let runtime = new_runtime()?;
    Ok(play::Start {
        accounts: Accounts::open(),
        connect: Box::new(move |accounts, id| {
            let resolution = config.video.max_resolution.unwrap_or_default();
            let client = AuthClient::new(config.auth.client_id.clone(), Endpoints::production())?;
            let store = store::open_store_for(id)?.store;
            let (manager, client) = clients(client, store, resolution)?;
            let cloud = cloud_client(&manager, resolution, &config.cloud.region)?;
            Ok(SignedIn {
                manager,
                client,
                cloud,
                folder: accounts.folder_of(id),
            })
        }),
        runtime,
    })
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
    play::open_ui(options, Box::new(move || Ok(start_window(config)?))).map_err(CliError::from)
}

fn run_controllers() -> Result<(), CliError> {
    let names = controller_names()?;
    controllers::list_controllers(&names, &mut io::stdout().lock())?;
    Ok(())
}

fn run_sign_out() -> Result<(), CliError> {
    sign_out::sign_out(&mut Accounts::open(), &mut io::stdout().lock())?;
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
    use super::*;
    use seriousx_audio::CatchUp;
    use seriousx_core::{ScalingFilter, ViewMode};

    /// A whole path on this platform, as text that needs no escaping in TOML.
    const CLIPS: &str = if cfg!(windows) {
        "C:/data/clips"
    } else {
        "/data/clips"
    };

    #[test]
    fn an_account_is_added_and_chosen_by_name() {
        let parsed = |arguments: &[&str]| {
            let all = ["seriousx"].iter().chain(arguments);
            Cli::try_parse_from(all).unwrap().command
        };
        assert!(matches!(
            parsed(&["sign-in", "--add"]),
            Some(Command::SignIn { add: true, .. })
        ));
        assert_eq!(
            parsed(&["accounts"]),
            Some(Command::Accounts { chosen: None })
        );
        assert_eq!(
            parsed(&["accounts", "--use", "Player One"]),
            Some(Command::Accounts {
                chosen: Some("Player One".to_owned())
            })
        );
    }

    #[test]
    fn sign_in_takes_a_configuration_path() {
        let cli = Cli::try_parse_from(["seriousx", "sign-in", "--config", "some.toml"]).unwrap();

        assert_eq!(
            cli.command,
            Some(Command::SignIn {
                add: false,
                capture: None,
                config: Some(PathBuf::from("some.toml"))
            })
        );
    }

    #[test]
    fn sign_in_takes_a_folder_for_the_captured_replies() {
        let cli = Cli::try_parse_from(["seriousx", "sign-in", "--capture", "captures"]).unwrap();

        assert_eq!(
            cli.command,
            Some(Command::SignIn {
                add: false,
                capture: Some(PathBuf::from("captures")),
                config: None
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
            "--scaling-filter",
            "fsr1-sharpened",
            "--audio-catch-up",
            "speed-up",
        ])
        .unwrap();

        assert_eq!(
            cli.command,
            Some(Command::Play {
                console: None,
                game: None,
                cloud: None,
                cloud_region: None,
                timeout: DEFAULT_SESSION_TIMEOUT_SECS,
                decoder: Some("test-pattern".to_owned()),
                renderer: Some("wgpu".to_owned()),
                present_mode: Some(PresentModeArg::Immediate),
                input_device: None,
                max_resolution: None,
                scaling_filter: Some(ScalingFilterSetting::Fsr1Sharpened),
                audio_catch_up: Some(CatchUpSetting::SpeedUp),
                relay: None,
                replay: None,
                force_decoder_error: None,
                measure_input_delay: false,
                measure: false,
                receive_buffer: None,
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
                game: None,
                cloud: None,
                cloud_region: None,
                timeout: 90,
                decoder: None,
                renderer: None,
                present_mode: None,
                input_device: None,
                max_resolution: None,
                scaling_filter: None,
                audio_catch_up: None,
                relay: None,
                replay: None,
                force_decoder_error: None,
                measure_input_delay: false,
                measure: false,
                receive_buffer: None,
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
                game: None,
                cloud: None,
                cloud_region: None,
                timeout: DEFAULT_SESSION_TIMEOUT_SECS,
                decoder: None,
                renderer: None,
                present_mode: None,
                input_device: None,
                max_resolution: None,
                scaling_filter: None,
                audio_catch_up: None,
                relay: None,
                replay: None,
                force_decoder_error: None,
                measure_input_delay: false,
                measure: false,
                receive_buffer: None,
                config: None,
            })
        );
        assert_eq!(
            PresentMode::from(PresentModeArg::NoTearing),
            PresentMode::default()
        );
    }

    #[test]
    fn play_no_longer_takes_an_input_system() {
        let error =
            Cli::try_parse_from(["seriousx", "play", "--input-system", "native"]).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::UnknownArgument);
    }

    #[test]
    fn play_takes_the_hidden_flag_that_measures_the_input_delay() {
        let measured = |arguments: &[&str]| {
            let cli = Cli::try_parse_from(arguments.iter().copied()).unwrap();
            let Some(Command::Play {
                measure_input_delay,
                ..
            }) = cli.command
            else {
                panic!("not play");
            };
            measure_input_delay
        };

        assert!(measured(&["seriousx", "play", "--measure-input-delay"]));
        assert!(!measured(&["seriousx", "play"]));
    }

    #[test]
    fn play_takes_a_receive_buffer_within_its_limits() {
        let cli = Cli::try_parse_from(["seriousx", "play", "--receive-buffer", "4096"]).unwrap();
        let Some(Command::Play { receive_buffer, .. }) = cli.command else {
            panic!("not play");
        };
        assert_eq!(receive_buffer, ReceiveBuffer::from_kib(4096));

        for refused in ["255", "16385", "2mb", "-1"] {
            let error =
                Cli::try_parse_from(["seriousx", "play", "--receive-buffer", refused]).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::ValueValidation, "{refused}");
        }
    }

    #[test]
    fn play_takes_a_relay_port_within_its_limits() {
        let cli = Cli::try_parse_from(["seriousx", "play", "--relay", "40000"]).unwrap();
        let Some(Command::Play { relay, .. }) = cli.command else {
            panic!("not play");
        };
        assert_eq!(relay, RelayPort::new(40_000));

        for refused in ["1023", "65536", "0", "port", "-1"] {
            let error = Cli::try_parse_from(["seriousx", "play", "--relay", refused]).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::ValueValidation, "{refused}");
        }
    }

    #[test]
    fn the_relay_comes_from_the_command_line_else_the_file_when_on() {
        let none = || Overrides {
            decoder: None,
            renderer: None,
            present_mode: None,
            scaling_filter: None,
            audio_catch_up: None,
            receive_buffer: None,
            relay: None,
            replay: None,
        };
        let on = config_from("[relay]\nenabled = true\nport = 30000\n");
        let off = config_from("[relay]\nenabled = false\nport = 30000\n");

        assert_eq!(video_options(none(), &config_from("")).relay, None);
        assert_eq!(video_options(none(), &off).relay, None);
        assert_eq!(video_options(none(), &on).relay, RelayPort::new(30_000));
        assert_eq!(
            video_options(none(), &config_from("[relay]\nenabled = true\n")).relay,
            Some(RelayPort::default())
        );
        let given = Overrides {
            relay: RelayPort::new(40_000),
            ..none()
        };
        assert_eq!(video_options(given, &off).relay, RelayPort::new(40_000));
    }

    #[test]
    fn play_takes_a_replay_length_within_its_limits() {
        let cli = Cli::try_parse_from(["seriousx", "play", "--replay", "60"]).unwrap();
        let Some(Command::Play { replay, .. }) = cli.command else {
            panic!("not play");
        };
        assert_eq!(replay, ReplaySeconds::new(60));

        for refused in ["9", "301", "0", "long", "-1"] {
            let error = Cli::try_parse_from(["seriousx", "play", "--replay", refused]).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::ValueValidation, "{refused}");
        }
    }

    #[test]
    fn the_replay_comes_from_the_command_line_else_the_file_when_on() {
        let none = Overrides::default;
        let on = config_from("[replay]\nenabled = true\nseconds = 120\n");
        let off = config_from("[replay]\nenabled = false\nseconds = 120\n");

        assert_eq!(video_options(none(), &config_from("")).replay, None);
        assert_eq!(video_options(none(), &off).replay, None);
        assert_eq!(video_options(none(), &on).replay, ReplaySeconds::new(120));
        assert_eq!(
            video_options(none(), &config_from("[replay]\nenabled = true\n")).replay,
            Some(ReplaySeconds::default())
        );
        let given = Overrides {
            replay: ReplaySeconds::new(45),
            ..none()
        };
        assert_eq!(video_options(given, &off).replay, ReplaySeconds::new(45));
    }

    #[test]
    fn the_receive_buffer_comes_from_the_command_line_else_the_file_else_two_mebibytes() {
        let none = || Overrides {
            decoder: None,
            renderer: None,
            present_mode: None,
            scaling_filter: None,
            audio_catch_up: None,
            receive_buffer: None,
            relay: None,
            replay: None,
        };
        let file = config_from("[network]\nreceive_buffer_kib = 512\n");

        assert_eq!(
            video_options(none(), &config_from("")).receive_buffer,
            ReceiveBuffer::default()
        );
        assert_eq!(
            video_options(none(), &file).receive_buffer,
            ReceiveBuffer::from_kib(512).unwrap()
        );
        let given = Overrides {
            receive_buffer: ReceiveBuffer::from_kib(8192),
            ..none()
        };
        assert_eq!(
            video_options(given, &file).receive_buffer,
            ReceiveBuffer::from_kib(8192).unwrap()
        );
    }

    #[test]
    fn play_takes_the_hidden_flag_that_measures_the_performance() {
        let measured = |arguments: &[&str]| {
            let cli = Cli::try_parse_from(arguments.iter().copied()).unwrap();
            let Some(Command::Play { measure, .. }) = cli.command else {
                panic!("not play");
            };
            measure
        };

        assert!(measured(&["seriousx", "play", "--measure"]));
        assert!(!measured(&["seriousx", "play"]));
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
        assert_eq!(
            input_choice(
                Some(InputDeviceName::new("virtual pad").unwrap()),
                &Config::default()
            ),
            DeviceChoice::VirtualPad
        );
    }

    #[test]
    fn play_and_record_take_a_highest_resolution() {
        let cli = Cli::try_parse_from(["seriousx", "play", "--max-resolution", "reduced"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Command::Play {
                max_resolution: Some(ResolutionSetting::Reduced),
                ..
            })
        ));

        let cli = Cli::try_parse_from([
            "seriousx",
            "record",
            "--output",
            "a.h264",
            "--max-resolution=full",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Some(Command::Record {
                max_resolution: Some(ResolutionSetting::Full),
                ..
            })
        ));

        let error =
            Cli::try_parse_from(["seriousx", "play", "--max-resolution", "720p"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidValue);
        assert!(Cli::try_parse_from(["seriousx", "session", "--max-resolution", "full"]).is_err());
    }

    #[test]
    fn play_refuses_an_unknown_present_mode() {
        assert!(Cli::try_parse_from(["seriousx", "play", "--present-mode", "fast"]).is_err());
    }

    #[test]
    fn play_takes_each_scaling_filter_and_refuses_an_unknown_one() {
        for setting in ScalingFilterSetting::ALL {
            let cli = Cli::try_parse_from(["seriousx", "play", "--scaling-filter", setting.name()])
                .unwrap();
            let Some(Command::Play { scaling_filter, .. }) = cli.command else {
                panic!("not play: {:?}", cli.command);
            };
            assert_eq!(scaling_filter, Some(setting));
        }
        let error =
            Cli::try_parse_from(["seriousx", "play", "--scaling-filter", "nearest"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidValue);
        assert!(
            error
                .to_string()
                .contains("lanczos3, nis and nis-sharpened"),
            "{error}"
        );
    }

    #[test]
    fn the_forced_decoder_error_takes_5_to_3600_seconds_and_is_not_in_the_help() {
        let cli = Cli::try_parse_from(["seriousx", "play", "--force-decoder-error", "30"]).unwrap();
        let Some(Command::Play {
            force_decoder_error,
            ..
        }) = cli.command
        else {
            panic!("not play: {:?}", cli.command);
        };
        assert_eq!(force_decoder_error, Some(30));
        for refused in ["4", "3601", "soon"] {
            assert!(
                Cli::try_parse_from(["seriousx", "play", "--force-decoder-error", refused])
                    .is_err(),
                "{refused}"
            );
        }

        let help = Cli::try_parse_from(["seriousx", "play", "--help"])
            .unwrap_err()
            .to_string();
        assert!(!help.contains("force-decoder-error"), "{help}");
    }

    #[test]
    fn play_refuses_an_unknown_audio_catch_up() {
        assert!(Cli::try_parse_from(["seriousx", "play", "--audio-catch-up", "skip"]).is_err());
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
    fn library_takes_a_console_and_play_takes_a_game() {
        let cli = Cli::try_parse_from(["seriousx", "library"]).unwrap();
        assert_eq!(
            cli.command,
            Some(Command::Library {
                console: None,
                config: None
            })
        );
        let cli = Cli::try_parse_from([
            "seriousx",
            "library",
            "--console",
            "Den",
            "--config",
            "some.toml",
        ])
        .unwrap();
        assert_eq!(
            cli.command,
            Some(Command::Library {
                console: Some("Den".to_owned()),
                config: Some(PathBuf::from("some.toml"))
            })
        );

        let cli = Cli::try_parse_from(["seriousx", "play", "--game", "Contoso Racing"]).unwrap();
        let Some(Command::Play { game, .. }) = cli.command else {
            panic!("not play: {:?}", cli.command);
        };
        assert_eq!(game.as_deref(), Some("Contoso Racing"));
    }

    #[test]
    fn cloud_lists_the_games_and_play_takes_one_without_a_console() {
        let cli = Cli::try_parse_from(["seriousx", "cloud", "--config", "some.toml"]).unwrap();
        assert_eq!(
            cli.command,
            Some(Command::Cloud {
                region: None,
                config: Some(PathBuf::from("some.toml"))
            })
        );

        let cli = Cli::try_parse_from(["seriousx", "play", "--cloud", "Contoso Racing"]).unwrap();
        let Some(Command::Play { cloud, .. }) = cli.command else {
            panic!("not play: {:?}", cli.command);
        };
        assert_eq!(cloud.as_deref(), Some("Contoso Racing"));
        for other in ["--console", "--game"] {
            let error =
                Cli::try_parse_from(["seriousx", "play", "--cloud", "A", other, "B"]).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::ArgumentConflict, "{other}");
        }
    }

    #[test]
    fn the_cloud_region_goes_with_a_cloud_game_or_the_list() {
        let cli = Cli::try_parse_from(["seriousx", "cloud", "--cloud-region", "RegionOne"]);
        let Some(Command::Cloud { region, .. }) = cli.unwrap().command else {
            panic!("not cloud");
        };
        assert_eq!(region, CloudRegion::new("RegionOne"));

        let play = |options: &[&str]| {
            Cli::try_parse_from([&["seriousx", "play"], options].concat())
                .map(|cli| match cli.command {
                    Some(Command::Play { cloud_region, .. }) => cloud_region,
                    other => panic!("not play: {other:?}"),
                })
                .map_err(|error| error.kind())
        };
        assert_eq!(play(&["--cloud", "A"]), Ok(None));
        // An empty one replaces the file's by Microsoft's choice.
        assert_eq!(
            play(&["--cloud", "A", "--cloud-region", ""]),
            Ok(Some(CloudRegion::AUTOMATIC))
        );
        assert_eq!(
            play(&["--cloud", "A", "--cloud-region", "Régión"]),
            Err(ErrorKind::ValueValidation)
        );
        assert_eq!(
            play(&["--cloud-region", "RegionOne"]),
            Err(ErrorKind::MissingRequiredArgument)
        );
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
                max_resolution: None,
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

        assert_eq!(error.kind(), ErrorKind::DisplayHelp);
        assert!(
            error
                .to_string()
                .contains("Without a command, the window of the UI opens.")
        );
    }

    #[test]
    fn the_help_lists_every_subcommand_and_every_option_not_hidden() {
        let top = Cli::try_parse_from(["seriousx", "--help"])
            .unwrap_err()
            .to_string();
        for command in PROGRAM.commands {
            assert!(
                top.contains(&format!("  {} ", command.name)),
                "{}",
                command.name
            );

            let help = Cli::try_parse_from(["seriousx", command.name, "--help"]).unwrap_err();
            assert_eq!(help.kind(), ErrorKind::DisplayHelp);
            let text = help.to_string();
            for option in command.options {
                assert_eq!(
                    text.contains(&format!("--{}", option.name)),
                    !option.hidden,
                    "{}: {}",
                    command.name,
                    option.name
                );
            }
            assert!(text.contains("--verbose"), "{}", command.name);
        }
    }

    #[test]
    fn the_defaults_in_the_help_are_the_ones_used() {
        let default_of = |command: &str, option: &str| {
            PROGRAM
                .commands
                .iter()
                .find(|spec| spec.name == command)
                .and_then(|spec| spec.options.iter().find(|spec| spec.name == option))
                .and_then(|spec| spec.default)
                .unwrap()
                .parse::<u64>()
                .unwrap()
        };

        for command in ["session", "record", "play"] {
            assert_eq!(
                default_of(command, "timeout"),
                DEFAULT_SESSION_TIMEOUT_SECS,
                "{command}"
            );
        }
        assert_eq!(default_of("record", "seconds"), DEFAULT_RECORD_SECS);
    }

    #[test]
    fn an_unknown_subcommand_is_a_usage_error() {
        let error = Cli::try_parse_from(["seriousx", "no-such-command"]).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::InvalidSubcommand);
    }

    #[test]
    fn a_named_configuration_file_that_is_missing_is_an_error() {
        let path = std::env::temp_dir().join("seriousx-cli-test-no-such-file.toml");

        let error = run_sign_in(false, None, Some(&path)).unwrap_err();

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
            "[video]\ndecoder = \"gpu-video\"\nrenderer = \"wgpu\"\npresent_mode = \"vsync\"\nscaling_filter = \"fsr1\"\nview_mode = \"crop\"\n[recording]\nfolder = \"{CLIPS}\"\n"
        ));

        let options = video_options(Overrides::default(), &config);

        assert_eq!(options.decoder.as_deref(), Some("gpu-video"));
        assert_eq!(options.renderer.as_deref(), Some("wgpu"));
        assert_eq!(options.present_mode, PresentMode::Vsync);
        assert_eq!(options.scaling_filter, ScalingFilter::Fsr1);
        assert_eq!(options.view_mode, ViewMode::Crop);
        assert_eq!(options.recordings_folder, Some(PathBuf::from(CLIPS)));
    }

    #[test]
    fn the_command_line_replaces_the_files_video_options() {
        let config = config_from(
            "[video]\ndecoder = \"gpu-video\"\npresent_mode = \"vsync\"\nscaling_filter = \"catmull-rom\"\n",
        );

        let options = video_options(
            Overrides {
                decoder: Some("test-pattern".to_owned()),
                renderer: Some("wgpu".to_owned()),
                present_mode: Some(PresentModeArg::Immediate),
                scaling_filter: Some(ScalingFilterSetting::Lanczos3),
                audio_catch_up: Some(CatchUpSetting::SpeedUp),
                receive_buffer: ReceiveBuffer::from_kib(8192),
                relay: None,
                replay: None,
            },
            &config,
        );

        assert_eq!(options.decoder.as_deref(), Some("test-pattern"));
        assert_eq!(options.renderer.as_deref(), Some("wgpu"));
        assert_eq!(options.present_mode, PresentMode::Immediate);
        assert_eq!(options.scaling_filter, ScalingFilter::Lanczos3);
        assert_eq!(options.audio_catch_up, CatchUp::SpeedUp);
    }

    #[test]
    fn without_either_the_defaults_apply() {
        let options = video_options(Overrides::default(), &Config::default());

        assert_eq!(options.decoder, None);
        assert_eq!(options.renderer, None);
        assert_eq!(options.present_mode, PresentMode::NoTearing);
        assert_eq!(options.scaling_filter, ScalingFilter::Bilinear);
        assert_eq!(options.view_mode, ViewMode::Native);
        assert_eq!(options.audio_catch_up, CatchUp::Drop);
        assert_eq!(options.recordings_folder, None);
    }
}
