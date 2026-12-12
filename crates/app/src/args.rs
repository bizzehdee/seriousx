//! A small command-line parser: subcommands with long options, read
//! against a table that also gives the help text (T127, in place of
//! `clap`).

use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    fmt,
    io::{self, Write},
    process,
};

/// The name of the program in usage lines, whatever its file is called.
pub const PROGRAM: &str = "seriousx";

/// The exit code of a command line that cannot be used.
const USAGE_EXIT_CODE: i32 = 2;

/// One option of a subcommand, or of the program.
#[derive(Debug)]
pub struct OptSpec {
    /// The long name, without the leading `--`.
    pub name: &'static str,
    /// The name of its value in the help, such as `PATH`; none for a flag.
    pub value: Option<&'static str>,
    /// The help, in paragraphs separated by blank lines.
    pub help: &'static str,
    /// The default, shown in the help.
    pub default: Option<&'static str>,
    /// The values it accepts, each with its help; empty when any is.
    pub values: &'static [(&'static str, &'static str)],
    /// Whether the subcommand needs it.
    pub required: bool,
    /// Left out of the help: an option purely for debugging or tests, which
    /// is parsed as any other.
    pub hidden: bool,
}

/// One subcommand.
#[derive(Debug)]
pub struct CommandSpec {
    pub name: &'static str,
    /// The help, in paragraphs separated by blank lines; the first is the
    /// summary in the list of subcommands.
    pub help: &'static str,
    pub options: &'static [OptSpec],
}

/// The program: its help, its own options and its subcommands.
#[derive(Debug)]
pub struct ProgramSpec {
    pub help: &'static str,
    pub version: &'static str,
    /// Options accepted before and after any subcommand, such as `verbose`.
    pub global: &'static [OptSpec],
    pub commands: &'static [CommandSpec],
}

/// What a command line gave.
#[derive(Debug, Default)]
pub struct Matches {
    /// The global flags that were given.
    pub flags: Vec<&'static str>,
    /// The subcommand, if any.
    pub command: Option<&'static CommandSpec>,
    /// Each option of the subcommand that was given, with its value.
    values: BTreeMap<&'static str, OsString>,
}

impl Matches {
    /// Whether the global flag `name` was given.
    pub fn flag(&self, name: &str) -> bool {
        self.flags.contains(&name)
    }

    /// The value of option `name`, if given.
    pub fn value(&self, name: &str) -> Option<&OsStr> {
        self.values.get(name).map(OsString::as_os_str)
    }

    /// Whether the subcommand's flag `name` was given.
    pub fn has(&self, name: &str) -> bool {
        self.values.contains_key(name)
    }
}

/// Why a command line was not run, as `clap` named the cases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// The help was asked for: not an error.
    DisplayHelp,
    /// The version was asked for: not an error.
    DisplayVersion,
    InvalidSubcommand,
    UnknownArgument,
    ArgumentConflict,
    MissingValue,
    MissingRequiredArgument,
    /// A value outside the accepted ones of a list.
    InvalidValue,
    /// A value that does not pass its check, such as a number out of range.
    ValueValidation,
}

/// A command line that is not run: help or version to print, or a usage
/// error with its message and usage line.
#[derive(Debug)]
pub struct ArgsError {
    kind: ErrorKind,
    /// The help or version text, or the error with its usage line.
    text: String,
}

impl ArgsError {
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// A usage error of `command` (none for the program itself).
    pub fn usage(kind: ErrorKind, message: &str, command: Option<&CommandSpec>) -> Self {
        Self {
            kind,
            text: format!(
                "error: {message}\n\nUsage: {}\n\nFor more information, try '--help'.\n",
                usage_line(command)
            ),
        }
    }

    /// Prints the help, the version or the error, and ends the process:
    /// with 0 for help and version, on standard output; with 2 for an
    /// error, on standard error.
    pub fn exit(self) -> ! {
        let (code, written) = match self.kind {
            ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
                (0, io::stdout().lock().write_all(self.text.as_bytes()))
            }
            _ => (
                USAGE_EXIT_CODE,
                io::stderr().lock().write_all(self.text.as_bytes()),
            ),
        };
        // Nothing more can be told if the text cannot be written.
        let _ = written;
        process::exit(code)
    }
}

impl fmt::Display for ArgsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for ArgsError {}

/// Parses `arguments`, whose first item is the program's path, against
/// `program`.
pub fn parse<I, T>(program: &'static ProgramSpec, arguments: I) -> Result<Matches, ArgsError>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let mut matches = Matches::default();
    let mut arguments = arguments.into_iter().map(Into::into).skip(1);
    while let Some(argument) = arguments.next() {
        let text = argument.to_string_lossy();
        let command = matches.command;
        if text == "--help" || text == "-h" {
            return Err(help_error(program, command));
        }
        if (text == "--version" || text == "-V") && command.is_none() {
            return Err(ArgsError {
                kind: ErrorKind::DisplayVersion,
                text: format!("{PROGRAM} {}\n", program.version),
            });
        }
        if let Some(long) = text.strip_prefix("--") {
            let (name, inline) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (long, None),
            };
            if let Some(global) = program.global.iter().find(|spec| spec.name == name) {
                if inline.is_some() {
                    return Err(unexpected(&text, command));
                }
                matches.flags.push(global.name);
                continue;
            }
            let Some(command) = command else {
                return Err(unexpected(&text, None));
            };
            let Some(spec) = command.options.iter().find(|spec| spec.name == name) else {
                return Err(unexpected(&text, Some(command)));
            };
            if matches.values.contains_key(spec.name) {
                return Err(ArgsError::usage(
                    ErrorKind::ArgumentConflict,
                    &format!("the argument '--{name}' cannot be used multiple times"),
                    Some(command),
                ));
            }
            // A flag takes no value; given, it is kept with an empty one.
            if spec.value.is_none() {
                if inline.is_some() {
                    return Err(unexpected(&text, Some(command)));
                }
                matches.values.insert(spec.name, OsString::new());
                continue;
            }
            // The value keeps the system's encoding: a path need not be
            // UTF-8.
            let value = match inline {
                Some(_) => value_after_equals(&argument),
                None => arguments.next(),
            };
            let Some(value) = value else {
                return Err(ArgsError::usage(
                    ErrorKind::MissingValue,
                    &format!(
                        "a value is required for '--{name} <{}>' but none was supplied",
                        spec.value.unwrap_or("VALUE")
                    ),
                    Some(command),
                ));
            };
            matches.values.insert(spec.name, value);
            continue;
        }
        if command.is_some() || text.starts_with('-') {
            return Err(unexpected(&text, command));
        }
        if text == "help" {
            let named = arguments
                .next()
                .map(|name| name.to_string_lossy().into_owned());
            let command = match named {
                Some(name) => Some(find_command(program, &name)?),
                None => None,
            };
            return Err(help_error(program, command));
        }
        matches.command = Some(find_command(program, &text)?);
    }
    if let Some(command) = matches.command
        && let Some(missing) = command
            .options
            .iter()
            .find(|spec| spec.required && !matches.values.contains_key(spec.name))
    {
        return Err(ArgsError::usage(
            ErrorKind::MissingRequiredArgument,
            &format!(
                "the following required arguments were not provided:\n  --{} <{}>",
                missing.name,
                missing.value.unwrap_or("VALUE")
            ),
            Some(command),
        ));
    }
    Ok(matches)
}

fn find_command(
    program: &'static ProgramSpec,
    name: &str,
) -> Result<&'static CommandSpec, ArgsError> {
    program
        .commands
        .iter()
        .find(|command| command.name == name)
        .ok_or_else(|| {
            ArgsError::usage(
                ErrorKind::InvalidSubcommand,
                &format!("unrecognized subcommand '{name}'"),
                None,
            )
        })
}

fn unexpected(argument: &str, command: Option<&CommandSpec>) -> ArgsError {
    ArgsError::usage(
        ErrorKind::UnknownArgument,
        &format!("unexpected argument '{argument}' found"),
        command,
    )
}

/// The part of `--name=value` after the first `=`, in the system's
/// encoding.
fn value_after_equals(argument: &OsStr) -> Option<OsString> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        let bytes = argument.as_bytes();
        let at = bytes.iter().position(|&byte| byte == b'=')?;
        Some(OsString::from_vec(bytes[at + 1..].to_vec()))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let wide: Vec<u16> = argument.encode_wide().collect();
        let at = wide.iter().position(|&unit| unit == u16::from(b'='))?;
        Some(OsString::from_wide(&wide[at + 1..]))
    }
}

/// The usage line of `command`, or of the program.
fn usage_line(command: Option<&CommandSpec>) -> String {
    match command {
        None => format!("{PROGRAM} [OPTIONS] [COMMAND]"),
        Some(command) => {
            let mut line = format!("{PROGRAM} {} [OPTIONS]", command.name);
            for spec in command.options.iter().filter(|spec| spec.required) {
                line.push_str(&format!(
                    " --{} <{}>",
                    spec.name,
                    spec.value.unwrap_or("VALUE")
                ));
            }
            line
        }
    }
}

fn help_error(program: &ProgramSpec, command: Option<&CommandSpec>) -> ArgsError {
    ArgsError {
        kind: ErrorKind::DisplayHelp,
        text: help_text(program, command),
    }
}

/// The help of `command`, or of the program.
pub fn help_text(program: &ProgramSpec, command: Option<&CommandSpec>) -> String {
    let mut text = String::new();
    let help = command.map_or(program.help, |command| command.help);
    text.push_str(help);
    text.push_str(&format!("\n\nUsage: {}\n", usage_line(command)));
    if command.is_none() {
        text.push_str("\nCommands:\n");
        let width = program
            .commands
            .iter()
            .map(|command| command.name.len())
            .chain(std::iter::once("help".len()))
            .max()
            .unwrap_or(0);
        for command in program.commands {
            text.push_str(&format!(
                "  {:<width$}  {}\n",
                command.name,
                summary(command.help)
            ));
        }
        text.push_str(&format!(
            "  {:<width$}  Print this message or the help of the given subcommand\n",
            "help"
        ));
    }
    text.push_str("\nOptions:\n");
    let options = command.map_or(&[][..], |command| command.options);
    for spec in options
        .iter()
        .chain(program.global)
        .filter(|spec| !spec.hidden)
    {
        option_help(&mut text, spec);
    }
    text.push_str("  -h, --help\n          Print help\n");
    if command.is_none() {
        text.push_str("\n  -V, --version\n          Print version\n");
    }
    text
}

/// The first paragraph of `help`, without its final full stop.
fn summary(help: &str) -> &str {
    let first = help.split("\n\n").next().unwrap_or(help);
    first.strip_suffix('.').unwrap_or(first)
}

fn option_help(text: &mut String, spec: &OptSpec) {
    match spec.value {
        Some(value) => text.push_str(&format!("      --{} <{value}>\n", spec.name)),
        None => text.push_str(&format!("      --{}\n", spec.name)),
    }
    for (index, paragraph) in spec.help.split("\n\n").enumerate() {
        if index > 0 {
            text.push('\n');
        }
        text.push_str(&format!("          {paragraph}\n"));
    }
    if let Some(default) = spec.default {
        text.push_str(&format!("\n          [default: {default}]\n"));
    }
    if !spec.values.is_empty() {
        text.push_str("\n          Possible values:\n");
        let width = spec
            .values
            .iter()
            .map(|(name, _)| name.len())
            .max()
            .unwrap_or(0)
            + 1;
        for (name, help) in spec.values {
            text.push_str(&format!(
                "          - {:<width$} {help}\n",
                format!("{name}:")
            ));
        }
    }
    text.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLOBAL: &[OptSpec] = &[OptSpec {
        name: "verbose",
        value: None,
        help: "Say more.",
        default: None,
        values: &[],
        required: false,
        hidden: false,
    }];

    const COMMANDS: &[CommandSpec] = &[CommandSpec {
        name: "record",
        help: "Write a file.\n\nThe file is raw.",
        options: &[
            OptSpec {
                name: "output",
                value: Some("PATH"),
                help: "The file to write.",
                default: None,
                values: &[],
                required: true,
                hidden: false,
            },
            OptSpec {
                name: "seconds",
                value: Some("SECONDS"),
                help: "How long.",
                default: Some("10"),
                values: &[],
                required: false,
                hidden: false,
            },
            OptSpec {
                name: "quiet",
                value: None,
                help: "Say less.",
                default: None,
                values: &[],
                required: false,
                hidden: false,
            },
            OptSpec {
                name: "break-it",
                value: Some("SECONDS"),
                help: "Break it, for a test.",
                default: None,
                values: &[],
                required: false,
                hidden: true,
            },
        ],
    }];

    const PROGRAM_SPEC: ProgramSpec = ProgramSpec {
        help: "A test program.",
        version: "1.2.3",
        global: GLOBAL,
        commands: COMMANDS,
    };

    static SPEC: ProgramSpec = PROGRAM_SPEC;

    fn parse_strs(arguments: &[&str]) -> Result<Matches, ArgsError> {
        parse(
            &SPEC,
            std::iter::once("seriousx").chain(arguments.iter().copied()),
        )
    }

    #[test]
    fn a_value_follows_its_option_or_an_equals_sign() {
        for arguments in [
            &["record", "--output", "a.h264", "--seconds", "5"][..],
            &["record", "--output=a.h264", "--seconds=5"][..],
        ] {
            let matches = parse_strs(arguments).unwrap();

            assert_eq!(matches.command.unwrap().name, "record");
            assert_eq!(matches.value("output"), Some(OsStr::new("a.h264")));
            assert_eq!(matches.value("seconds"), Some(OsStr::new("5")));
        }
    }

    #[test]
    fn a_subcommands_flag_takes_no_value() {
        let matches = parse_strs(&["record", "--quiet", "--output", "a"]).unwrap();

        assert!(matches.has("quiet"));
        assert_eq!(matches.value("output"), Some(OsStr::new("a")));
        assert!(
            !parse_strs(&["record", "--output", "a"])
                .unwrap()
                .has("quiet")
        );
        assert_eq!(
            parse_strs(&["record", "--output", "a", "--quiet=yes"])
                .unwrap_err()
                .kind(),
            ErrorKind::UnknownArgument
        );
    }

    #[test]
    fn an_equals_sign_in_the_value_is_kept() {
        let matches = parse_strs(&["record", "--output=a=b.h264"]).unwrap();

        assert_eq!(matches.value("output"), Some(OsStr::new("a=b.h264")));
    }

    #[test]
    fn a_global_flag_goes_before_or_after_the_subcommand() {
        assert!(
            parse_strs(&["--verbose", "record", "--output", "a"])
                .unwrap()
                .flag("verbose")
        );
        assert!(
            parse_strs(&["record", "--output", "a", "--verbose"])
                .unwrap()
                .flag("verbose")
        );
        assert!(
            !parse_strs(&["record", "--output", "a"])
                .unwrap()
                .flag("verbose")
        );
    }

    #[test]
    fn usage_errors_have_their_kind() {
        for (arguments, kind) in [
            (&["nothing"][..], ErrorKind::InvalidSubcommand),
            (
                &["record", "--output", "a", "--colour"][..],
                ErrorKind::UnknownArgument,
            ),
            (&["--output", "a"][..], ErrorKind::UnknownArgument),
            (
                &["record", "--output", "a", "extra"][..],
                ErrorKind::UnknownArgument,
            ),
            (
                &["record", "--output", "a", "--output", "b"][..],
                ErrorKind::ArgumentConflict,
            ),
            (&["record", "--output"][..], ErrorKind::MissingValue),
            (&["record"][..], ErrorKind::MissingRequiredArgument),
            (&["--verbose=yes"][..], ErrorKind::UnknownArgument),
        ] {
            let error = parse_strs(arguments).unwrap_err();

            assert_eq!(error.kind(), kind, "{arguments:?}");
            assert!(error.to_string().starts_with("error: "), "{error}");
            assert!(error.to_string().contains("Usage: seriousx"), "{error}");
        }
    }

    #[test]
    fn help_and_version_are_given_as_their_text() {
        let error = parse_strs(&["--version"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DisplayVersion);
        assert_eq!(error.to_string(), "seriousx 1.2.3\n");

        for arguments in [&["--help"][..], &["-h"][..], &["help"][..]] {
            let error = parse_strs(arguments).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::DisplayHelp);
            let text = error.to_string();
            assert!(
                text.starts_with("A test program.\n\nUsage: seriousx [OPTIONS] [COMMAND]"),
                "{text}"
            );
            assert!(text.contains("  record  Write a file\n"), "{text}");
            assert!(
                text.contains("      --verbose\n          Say more.\n"),
                "{text}"
            );
            assert!(text.contains("-V, --version"), "{text}");
        }
    }

    #[test]
    fn a_subcommand_has_its_own_help() {
        for arguments in [&["record", "--help"][..], &["help", "record"][..]] {
            let text = parse_strs(arguments).unwrap_err().to_string();

            assert!(
                text.starts_with("Write a file.\n\nThe file is raw.\n\n"),
                "{text}"
            );
            assert!(
                text.contains("Usage: seriousx record [OPTIONS] --output <PATH>"),
                "{text}"
            );
            assert!(
                text.contains(
                    "      --seconds <SECONDS>\n          How long.\n\n          [default: 10]\n"
                ),
                "{text}"
            );
            assert!(!text.contains("--version"), "{text}");
        }
        assert_eq!(
            parse_strs(&["help", "nothing"]).unwrap_err().kind(),
            ErrorKind::InvalidSubcommand
        );
    }

    #[test]
    fn a_hidden_option_is_parsed_but_left_out_of_the_help() {
        let matches = parse_strs(&["record", "--output", "a.h264", "--break-it", "7"]).unwrap();
        assert_eq!(matches.value("break-it"), Some(OsStr::new("7")));

        let text = parse_strs(&["record", "--help"]).unwrap_err().to_string();
        assert!(!text.contains("break-it"), "{text}");
        assert!(text.contains("--seconds"), "{text}");
    }
}
