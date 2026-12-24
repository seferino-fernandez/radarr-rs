//! The library entry point: parsing, the commands that need no server, the
//! runtime for those that do, and the exit policy.

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use anstream::{AutoStream, ColorChoice};
use clap::parser::ValueSource;
use clap::{CommandFactory, FromArgMatches};
use radarr_core::env::{Env, MapEnv, SystemEnv};
use radarr_core::{Config, ConfigOverrides, RadarrClient, SecretString};

use crate::args::{Cli, Command, Local};
use crate::catalogue::Invocation;
use crate::commands::{completions, man};
use crate::confirm::confirm;
use crate::error::{CliError, CliResult, IoError, error_text};
use crate::input::Input;
use crate::logging::{self, Sink};
use crate::output::{Outcome, StdoutError, TableWidth, emit};

/// Returns the `radarr` command tree, for shell completion and documentation tools.
///
/// # Examples
///
/// ```
/// let cmd = radarr_cli::command();
/// assert_eq!(cmd.get_name(), "radarr");
/// assert!(cmd.find_subcommand("movies").is_some());
/// ```
pub fn command() -> clap::Command {
    Cli::command()
}

/// Runs the CLI on `argv` with the process environment and returns its exit status.
///
/// Results go to `out` and errors to `err`. JSON bodies given as `-` and
/// the answer to a destructive command's prompt are read from `stdin`. Log
/// lines stream to the process's stderr. Help and usage errors are coloured,
/// and tables cut to the terminal's width, as the process's stdout and stderr
/// allow, so pass those as `out` and `err`.
///
/// When the environment variable `COMPLETE` names a shell, the run answers that
/// shell's dynamic completion request instead of running a command.
///
/// The exit status is 0 on success, 1 on a runtime error, 2 on a usage error,
/// 3 for a failed check and 4 for queued work.
///
/// # Examples
///
/// A version request is answered before any configuration is read:
///
/// ```
/// use std::process::ExitCode;
///
/// use radarr_cli::Input;
///
/// let (mut out, mut err) = (Vec::new(), Vec::new());
/// let mut stdin = std::io::empty();
/// let status = radarr_cli::run(["radarr", "--version"], &mut out, &mut err, Input::new(&mut stdin));
///
/// assert_eq!(status, ExitCode::SUCCESS);
/// assert!(String::from_utf8(out)?.starts_with("radarr "));
/// # Ok::<(), std::string::FromUtf8Error>(())
/// ```
///
/// # Panics
///
/// Panics when a command that calls the API is run inside a Tokio runtime.
pub fn run<I, T>(argv: I, out: &mut dyn Write, err: &mut dyn Write, stdin: Input<'_>) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let session = Session {
        connect: Connect::Load(&SystemEnv),
        logs: &Sink::Stderr,
        style: Style::of_process(),
    };
    run_inner(argv, session, out, err, stdin)
}

/// Runs the CLI like [`run`], reading environment variables from `env` instead of the process.
///
/// The `RADARR_*` configuration variables, `RUST_LOG` and `COMPLETE` come
/// from `env`. All output is uncoloured and tables are drawn at full width.
/// Log lines are written to `err` when the command finishes.
///
/// # Panics
///
/// Panics when a command that calls the API is run inside a Tokio runtime.
pub fn run_with_env<I, T>(
    argv: I,
    env: &impl Env,
    out: &mut dyn Write,
    err: &mut dyn Write,
    stdin: Input<'_>,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let session = Session {
        connect: Connect::Load(env),
        logs: &Sink::captured(),
        style: Style::PLAIN,
    };
    run_inner(argv, session, out, err, stdin)
}

/// Runs the CLI like [`run`], sending every API request through `client`.
///
/// The configuration is never loaded: only `-v`/`-q` set the log level, and
/// no environment variable is read. All output is uncoloured and tables are
/// drawn at full width. Log lines are written to `err` when the command
/// finishes.
///
/// # Panics
///
/// Panics when a command that calls the API is run inside a Tokio runtime.
pub fn run_with_client<I, T>(
    argv: I,
    client: RadarrClient,
    out: &mut dyn Write,
    err: &mut dyn Write,
    stdin: Input<'_>,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let session = Session {
        connect: Connect::Use(client),
        logs: &Sink::captured(),
        style: Style::PLAIN,
    };
    run_inner(argv, session, out, err, stdin)
}

/// Where an API command's client comes from.
enum Connect<'a> {
    /// Built from the configuration loaded with these variables.
    Load(&'a dyn Env),
    /// Given ready to use.
    Use(RadarrClient),
}

/// Where an API command's client comes from, where it logs and how its
/// output looks.
struct Session<'a> {
    connect: Connect<'a>,
    logs: &'a Sink,
    style: Style,
}

/// How output looks: the colour of clap's messages on each stream, and the
/// width of tables.
#[derive(Clone, Copy)]
struct Style {
    out: ColorChoice,
    err: ColorChoice,
    width: TableWidth,
}

impl Style {
    /// Uncoloured text and full-width tables, for writers that are not the
    /// process's own streams.
    const PLAIN: Self = Self {
        out: ColorChoice::Never,
        err: ColorChoice::Never,
        width: TableWidth::Full,
    };

    /// What the process's stdout and stderr can show.
    fn of_process() -> Self {
        Self {
            out: AutoStream::choice(&io::stdout()),
            err: AutoStream::choice(&io::stderr()),
            width: TableWidth::detect(),
        }
    }
}

/// Lends a borrowed [`Env`] trait object to the generic config loader.
struct DynEnv<'a>(&'a dyn Env);

impl Env for DynEnv<'_> {
    fn get(&self, key: &str) -> Option<String> {
        self.0.get(key)
    }
}

fn run_inner<I, T>(
    argv: I,
    session: Session<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
    stdin: Input<'_>,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let argv: Vec<OsString> = argv.into_iter().map(Into::into).collect();
    if let Connect::Load(env) = session.connect
        && let Some(shell) = completions::requested(env)
    {
        return finish(complete(&shell, &argv, out), err);
    }
    match parse(argv) {
        Ok(parsed) => {
            let logs = session.logs;
            let result = execute(parsed, session, stdin, out, err);
            logs.flush_into(err);
            finish(result, err)
        }
        Err(error) => usage(&error, session.style, out, err),
    }
}

/// Answers a dynamic completion request from `shell` on `out`.
fn complete(shell: &str, argv: &[OsString], out: &mut dyn Write) -> CliResult<()> {
    let answer = completions::dynamic(shell, command(), argv)?;
    out.write_all(&answer)
        .and_then(|()| out.flush())
        .map_err(StdoutError::from)?;
    Ok(())
}

/// The parsed command line and what the typed [`Cli`] does not keep.
struct Parsed {
    cli: Cli,
    /// Whether `--output` was given rather than defaulted.
    explicit_output: bool,
}

fn parse<I, T>(argv: I) -> Result<Parsed, clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let mut matches = command().try_get_matches_from(argv)?;
    let explicit_output = matches.value_source("output") == Some(ValueSource::CommandLine);
    let cli = Cli::from_arg_matches_mut(&mut matches)?;
    Ok(Parsed {
        cli,
        explicit_output,
    })
}

/// Writes clap's help, version or usage error where clap would, with its
/// exit status: 0 for help and version, 2 for a usage error.
fn usage(error: &clap::Error, style: Style, out: &mut dyn Write, err: &mut dyn Write) -> ExitCode {
    let code = ExitCode::from(u8::try_from(error.exit_code()).unwrap_or(2));
    let (sink, choice): (&mut dyn Write, _) = if error.use_stderr() {
        (err, style.err)
    } else {
        (out, style.out)
    };
    let text = clap_text(error, choice);
    match sink.write_all(text.as_bytes()).and_then(|()| sink.flush()) {
        Ok(()) => code,
        Err(failed) if error.use_stderr() => fail(
            &IoError::new("failed writing to stderr", failed).into(),
            err,
        ),
        Err(failed) => fail(&StdoutError::from(failed).into(), err),
    }
}

/// Clap's message, styled unless `choice` turns colour off.
fn clap_text(error: &clap::Error, choice: ColorChoice) -> String {
    let rendered = error.render();
    if choice == ColorChoice::Never {
        rendered.to_string()
    } else {
        rendered.ansi().to_string()
    }
}

/// Runs the parsed command (the local ones directly, the API ones on a
/// current-thread runtime built for them) and writes its outcome.
fn execute(
    parsed: Parsed,
    session: Session<'_>,
    stdin: Input<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> CliResult<()> {
    let Parsed {
        cli,
        explicit_output,
    } = parsed;
    let width = session.style.width;
    let (outcome, format) = match cli.command {
        Command::Local(Local::Completions { shell }) => {
            (Outcome::raw(completions::run(shell, command())), cli.output)
        }
        Command::Local(Local::Man { out_dir }) => {
            man::run(command(), &out_dir)?;
            (Outcome::written(), cli.output)
        }
        Command::Operation(invocation) => {
            // Checked before config or the network, so a format the view
            // cannot write never costs a request.
            let format =
                invocation
                    .formats()
                    .resolve(cli.output, explicit_output, &invocation.path())?;
            let api = Api {
                config: ConfigOverrides {
                    config_path: cli.config,
                    base_url: cli.base_url,
                    api_key: cli.api_key.map(SecretString::from),
                },
                verbosity: cli.verbosity,
                yes: cli.yes,
            };
            (call(invocation, api, session, stdin, err)?, format)
        }
    };
    emit(&outcome, format, width, out, err)
}

/// The global options an API command uses.
struct Api {
    config: ConfigOverrides,
    verbosity: clap_verbosity_flag::Verbosity,
    yes: bool,
}

/// Decodes the command's input, connects, confirms a destructive command
/// and runs it: each step before the next, so bad input never loads the
/// config and a refusal never sends a request.
fn call(
    invocation: Box<dyn Invocation>,
    api: Api,
    Session { connect, logs, .. }: Session<'_>,
    mut stdin: Input<'_>,
    err: &mut dyn Write,
) -> CliResult<Outcome> {
    let prepared = invocation.prepare(&mut *stdin.reader)?;
    let (client, _subscriber) = match connect {
        Connect::Use(client) => {
            let subscriber = logging::init(err, api.verbosity, None, &MapEnv::new(), logs);
            (client, subscriber)
        }
        Connect::Load(env) => {
            let config = Config::load_with_env(api.config, &DynEnv(env))?;
            let subscriber =
                logging::init(err, api.verbosity, config.log.level.as_deref(), env, logs);
            (RadarrClient::from_config(&config)?, subscriber)
        }
    };
    if let Some(confirmation) = prepared.confirmation() {
        confirm(&confirmation, api.yes, &mut stdin, err)?;
    }
    block_on(prepared.run(&client))?
}

/// Runs `future` to its end on a current-thread runtime, without waiting for
/// blocking work it leaves behind, such as the DNS lookup of a request that
/// timed out.
fn block_on<F: Future>(future: F) -> Result<F::Output, IoError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| IoError::new("failed starting the async runtime", error))?;
    let output = runtime.block_on(future);
    // Dropping the runtime waits for its blocking threads.
    runtime.shutdown_background();
    Ok(output)
}

/// The exit status of a run that ended with `result`.
fn finish(result: CliResult<()>, err: &mut dyn Write) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&error, err),
    }
}

/// Maps `error` to its exit status, reporting it on `err` unless it is a
/// normal end of output.
fn fail(error: &CliError, err: &mut dyn Write) -> ExitCode {
    let code = error.exit_code();
    if code != ExitCode::SUCCESS {
        // Nothing is left to report to when stderr itself cannot be written.
        let _unreported = err.write_all(error_text(error).as_bytes());
    }
    code
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::output::OutputFormat;

    fn unknown_flag() -> clap::Error {
        let Err(error) = parse(["radarr", "--nope"]) else {
            panic!("an unknown flag must not parse");
        };
        error
    }

    fn parsed(args: &[&str]) -> Parsed {
        let Ok(parsed) = parse(args.iter().copied()) else {
            panic!("{args:?} must parse");
        };
        parsed
    }

    #[test]
    fn an_output_flag_anywhere_on_the_line_is_explicit() {
        for args in [
            ["radarr", "-o", "csv", "auto-tagging", "schema"],
            ["radarr", "auto-tagging", "schema", "--output", "csv"],
        ] {
            let parsed = parsed(&args);
            assert!(parsed.explicit_output, "{args:?}");
            assert_eq!(parsed.cli.output, OutputFormat::Csv, "{args:?}");
        }
    }

    #[test]
    fn the_default_output_is_not_explicit() {
        let parsed = parsed(&["radarr", "auto-tagging", "schema"]);
        assert!(!parsed.explicit_output);
        assert_eq!(parsed.cli.output, OutputFormat::Table);
    }

    #[test]
    fn the_command_path_names_the_group_section_and_leaf() {
        let path = |args: &[&str]| match parsed(args).cli.command {
            Command::Operation(invocation) => invocation.path(),
            Command::Local(_) => panic!("{args:?} is an API command"),
        };
        assert_eq!(path(&["radarr", "system", "status"]), "system status");
        assert_eq!(path(&["radarr", "status"]), "system status");
        assert_eq!(
            path(&["radarr", "settings", "naming", "get"]),
            "settings naming get"
        );
    }

    #[test]
    fn a_finished_run_does_not_wait_for_blocking_work_left_behind() {
        let begun = Instant::now();
        let left_behind = block_on(async {
            let (entered, running) = mpsc::channel();
            tokio::task::spawn_blocking(move || {
                entered.send(()).unwrap();
                thread::sleep(Duration::from_secs(10));
            });
            running.recv()
        });
        assert_eq!(left_behind.unwrap(), Ok(()));
        let elapsed = begun.elapsed();
        assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
    }

    struct Closed;

    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn help_cut_short_by_a_closed_stdout_still_exits_zero() {
        let Err(help) = parse(["radarr", "--help"]) else {
            panic!("--help must stop parsing");
        };
        let mut err = Vec::new();
        let code = usage(&help, Style::PLAIN, &mut Closed, &mut err);
        assert_eq!(code, ExitCode::SUCCESS);
        assert_eq!(err, b"");
    }

    #[test]
    fn a_usage_error_that_cannot_reach_stderr_exits_one() {
        let code = usage(&unknown_flag(), Style::PLAIN, &mut Vec::new(), &mut Closed);
        assert_eq!(code, ExitCode::FAILURE);
    }

    #[test]
    fn clap_text_is_plain_without_colour() {
        let text = clap_text(&unknown_flag(), ColorChoice::Never);
        assert!(
            text.starts_with("error: unexpected argument '--nope'"),
            "{text}"
        );
        assert!(!text.contains('\u{1b}'), "{text}");
    }

    #[test]
    fn clap_text_is_styled_with_colour() {
        let text = clap_text(&unknown_flag(), ColorChoice::Always);
        assert!(text.contains('\u{1b}'), "{text}");
    }
}
