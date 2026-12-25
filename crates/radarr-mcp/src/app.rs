//! Process startup: completions, man pages, config, logging and the client,
//! then serving over stdio.

use std::error::Error as _;
use std::ffi::OsString;
use std::fmt::Display;
use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches};
use radarr_core::RadarrClient;
use radarr_core::env::{Env, SystemEnv};

use crate::commands::{completions, man};
use crate::config::ServerConfig;
use crate::logging::{Logging, announce};
use crate::shared::{self, Args, Command};
use crate::stdio;
use crate::tools::AppTools;

/// Serves MCP over stdio, or emits completions or man pages, and returns the
/// process exit status.
pub(crate) fn run() -> ExitCode {
    let argv: Vec<OsString> = std::env::args_os().collect();
    let current_dir = std::env::current_dir().ok();
    let started = start(
        &argv,
        &SystemEnv,
        current_dir.as_deref(),
        &mut io::stdout(),
        &mut io::stderr(),
    );
    match started {
        Startup::Exit(code) => code,
        Startup::Serve(server) => server.serve(),
    }
}

/// What the process does once its arguments and configuration are read.
pub(crate) enum Startup {
    /// Nothing is served: the process exits with this status.
    Exit(ExitCode),
    /// Serves MCP with this server.
    Serve(Box<Server>),
}

/// A configured server, ready to log and serve.
pub(crate) struct Server {
    pub(crate) tools: AppTools,
    pub(crate) logging: Logging,
    pub(crate) read_only: bool,
}

impl Server {
    /// Logs to the process's stderr, then serves over stdio until the client
    /// disconnects.
    fn serve(self) -> ExitCode {
        let (subscriber, invalid_level) = self
            .logging
            .coloured(
                io::stderr().is_terminal(),
                SystemEnv.get("NO_COLOR").as_deref(),
            )
            .subscriber(io::stderr);
        if let Err(error) = tracing::subscriber::set_global_default(subscriber) {
            return fail(&mut io::stderr(), error);
        }
        announce(invalid_level.as_deref(), self.read_only);
        match stdio::serve(self.tools) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => fail(&mut io::stderr(), error),
        }
    }
}

/// Reads `argv` and the configuration from `env`, answering completion,
/// man-page, help and version requests and configuration failures on `out`
/// and `err`; otherwise returns the server to run.
pub(crate) fn start(
    argv: &[OsString],
    env: &impl Env,
    current_dir: Option<&Path>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Startup {
    match completions::dynamic(env, Args::command(), argv, current_dir) {
        Ok(Some(answer)) => return Startup::Exit(print(&answer, out, err)),
        Ok(None) => {}
        Err(error) => return Startup::Exit(fail(err, error)),
    }
    let args = match Args::command()
        .try_get_matches_from(argv)
        .and_then(|matches| Args::from_arg_matches(&matches))
    {
        Ok(args) => args,
        Err(error) => return Startup::Exit(clap_exit(&error, out, err)),
    };
    match &args.command {
        Some(Command::Completions { shell }) => {
            let script = completions::run(*shell, Args::command());
            return Startup::Exit(print(&script, out, err));
        }
        Some(Command::Man { out_dir }) => {
            return Startup::Exit(match man::run(Args::command(), out_dir) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => fail(err, error),
            });
        }
        None => {}
    }

    let mut config = match ServerConfig::load_with_env(args.config_overrides(), env) {
        Ok(config) => config,
        Err(error) => return Startup::Exit(fail(err, with_reason(&error))),
    };
    let logging = Logging::new(
        env.get("RUST_LOG").as_deref(),
        args.log_level(),
        config.core.log.level.as_deref(),
    );
    if let Some(error) = logging.unparsable() {
        // A closed stderr leaves nothing to report to.
        let _unreported = writeln!(
            err,
            "radarr-mcp: warning: RUST_LOG does not parse; ignoring it: {error}"
        );
    }
    shared::apply_read_only_flag(&mut config, &args);
    let client = match RadarrClient::from_config(&config.core) {
        Ok(client) => client,
        Err(error) => return Startup::Exit(fail(err, error.public_message())),
    };
    Startup::Serve(Box::new(Server {
        tools: AppTools::new(client, &config.mcp),
        logging,
        read_only: config.mcp.read_only,
    }))
}

/// Writes completion or help output to `out` and returns the exit status. A closed
/// pipe is a normal end of output; any other failed write is an error.
fn print(output: &[u8], out: &mut dyn Write, err: &mut dyn Write) -> ExitCode {
    match out.write_all(output).and_then(|()| out.flush()) {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
            fail(err, format_args!("failed writing to stdout: {error}"))
        }
        Ok(()) | Err(_) => ExitCode::SUCCESS,
    }
}

/// Writes clap's help, version or usage error, and returns the exit status.
fn clap_exit(error: &clap::Error, out: &mut dyn Write, err: &mut dyn Write) -> ExitCode {
    let text = error.render().to_string();
    if !error.use_stderr() {
        return print(text.as_bytes(), out, err);
    }
    // A closed stderr leaves nothing to report the failure on.
    let _unreported = err.write_all(text.as_bytes());
    u8::try_from(error.exit_code()).map_or(ExitCode::FAILURE, ExitCode::from)
}

/// The public message of a configuration `error` and, for a file that cannot
/// be read, the reason.
fn with_reason(error: &radarr_core::Error) -> String {
    let message = error.public_message();
    match error.source() {
        Some(reason) => format!("{message}: {reason}"),
        None => message.into_owned(),
    }
}

/// Reports on `err`, on one line, why the server cannot run, and fails.
fn fail(err: &mut dyn Write, message: impl Display) -> ExitCode {
    // A closed stderr leaves nothing to report the failure on.
    let _unreported = writeln!(err, "radarr-mcp: {message}");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::Path;
    use std::process::ExitCode;

    use radarr_core::env::MapEnv;
    use tempfile::NamedTempFile;

    use super::{Startup, start};
    use crate::log_capture::startup_log;

    /// One finished startup that served nothing.
    struct Exit {
        code: ExitCode,
        out: String,
        err: String,
    }

    fn argv(args: &[&str]) -> Vec<OsString> {
        std::iter::once("radarr-mcp")
            .chain(args.iter().copied())
            .map(OsString::from)
            .collect()
    }

    /// Starts with `args` and `env`, expecting no server.
    fn exit(args: &[&str], env: &MapEnv) -> Exit {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let Startup::Exit(code) = start(&argv(args), env, None, &mut out, &mut err) else {
            panic!("{args:?} started a server");
        };
        Exit {
            code,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }

    fn empty_config() -> NamedTempFile {
        NamedTempFile::new().unwrap()
    }

    fn path_of(config: &NamedTempFile) -> &str {
        config.path().to_str().unwrap()
    }

    #[test]
    fn help_lists_verbosity_flags() {
        let help = exit(&["--help"], &MapEnv::new());
        assert_eq!(help.code, ExitCode::SUCCESS);
        assert!(help.out.contains("--verbose"), "{}", help.out);
        assert!(help.out.contains("--quiet"), "{}", help.out);
    }

    #[test]
    fn an_unknown_flag_is_a_usage_error_on_stderr() {
        let usage = exit(&["--no-such-flag"], &MapEnv::new());
        assert_eq!(usage.code, ExitCode::from(2));
        assert_eq!(usage.out, "");
        assert!(usage.err.contains("--no-such-flag"), "{}", usage.err);
    }

    #[test]
    fn completions_generates_static_script() {
        let script = exit(&["completions", "bash"], &MapEnv::new());
        assert_eq!(script.code, ExitCode::SUCCESS);
        assert!(script.out.contains("radarr-mcp"), "{}", script.out);
    }

    #[test]
    fn completions_generates_nushell_script() {
        let script = exit(&["completions", "nushell"], &MapEnv::new());
        assert!(
            script.out.contains("export extern radarr-mcp"),
            "{}",
            script.out
        );
    }

    #[test]
    fn man_generates_pages() {
        let dir = tempfile::tempdir().unwrap();
        let pages = dir.path().join("man");
        let man = exit(&["man", pages.to_str().unwrap()], &MapEnv::new());
        assert_eq!(man.code, ExitCode::SUCCESS, "{}", man.err);
        assert!(pages.join("radarr-mcp.1").exists());
    }

    #[test]
    fn dynamic_completion_registration() {
        // With COMPLETE set and no completion args, the server prints its registration script.
        let script = exit(&[], &MapEnv::new().with("COMPLETE", "bash"));
        assert_eq!(script.code, ExitCode::SUCCESS);
        assert!(script.out.contains("COMPLETE"), "{}", script.out);
    }

    #[test]
    fn dynamic_completion_completes_the_words_after_the_separator() {
        let env = MapEnv::new().with("COMPLETE", "fish");
        let words = exit(&["--", "radarr-mcp", "comp"], &env);
        assert_eq!(words.code, ExitCode::SUCCESS, "{}", words.err);
        assert!(words.out.contains("completions"), "{}", words.out);
    }

    #[test]
    fn a_blank_or_zero_complete_is_not_a_completion_request() {
        for value in ["", "0"] {
            let help = exit(&["--help"], &MapEnv::new().with("COMPLETE", value));
            assert_eq!(help.code, ExitCode::SUCCESS, "{value:?}: {}", help.err);
            assert!(help.out.contains("--verbose"), "{value:?}: {}", help.out);
        }
    }

    #[test]
    fn registration_names_a_relative_program_path_from_the_current_dir() {
        let env = MapEnv::new().with("COMPLETE", "bash");
        let registration = |program: &str| {
            let mut out = Vec::new();
            let mut err = Vec::new();
            let argv = [OsString::from(program)];
            let Startup::Exit(code) =
                start(&argv, &env, Some(Path::new("/work")), &mut out, &mut err)
            else {
                panic!("{program} started a server");
            };
            assert_eq!(code, ExitCode::SUCCESS);
            String::from_utf8(out).unwrap()
        };
        let relative = registration("bin/radarr-mcp");
        assert!(relative.contains("/work/bin/radarr-mcp"), "{relative}");
        let bare = registration("radarr-mcp");
        assert!(!bare.contains("/work"), "{bare}");
    }

    #[test]
    fn an_unknown_completion_shell_fails_on_one_line() {
        let unknown = exit(&[], &MapEnv::new().with("COMPLETE", "/bin/tcsh"));
        assert_eq!(unknown.code, ExitCode::FAILURE);
        assert!(
            unknown.err.starts_with("radarr-mcp: unknown shell `tcsh`"),
            "{}",
            unknown.err
        );
    }

    #[test]
    fn a_config_failure_prints_one_line_and_exits_1() {
        let env = MapEnv::new()
            .with("RADARR_BASE_URL", "ftp://x")
            .with("RADARR_API_KEY", "test-key");
        let config = empty_config();
        let failed = exit(&["--config", path_of(&config)], &env);
        assert_eq!(failed.code, ExitCode::FAILURE);
        assert_eq!(failed.out, "");
        let lines: Vec<&str> = failed.err.lines().collect();
        assert_eq!(lines.len(), 1, "{}", failed.err);
        assert!(lines[0].starts_with("radarr-mcp: "), "{}", failed.err);
        assert!(lines[0].contains("RADARR_BASE_URL"), "{}", failed.err);
        assert!(!failed.err.contains("Error:"), "{}", failed.err);
    }

    #[test]
    fn a_missing_api_key_prints_one_line_and_exits_1() {
        let config = empty_config();
        let failed = exit(&["--config", path_of(&config)], &MapEnv::new());
        assert_eq!(failed.code, ExitCode::FAILURE);
        assert_eq!(failed.err.lines().count(), 1, "{}", failed.err);
        assert!(
            failed.err.starts_with("radarr-mcp: no API key configured"),
            "{}",
            failed.err
        );
    }

    #[test]
    fn an_unreadable_file_prints_one_line_naming_it_and_the_reason_and_exits_1() {
        let missing = "/nonexistent/radarr-mcp-file";
        let directory = tempfile::tempdir().unwrap();
        let directory = directory.path().to_str().unwrap();
        let readable = empty_config();
        let key = MapEnv::new().with("RADARR_API_KEY", "test-key");
        let key_file = MapEnv::new().with("RADARR_API_KEY_FILE", missing);
        for (config, env, expected) in [
            (missing, &key, format!("the config file {missing}: No such")),
            (
                directory,
                &key,
                format!("the config file {directory}: Is a directory"),
            ),
            (
                path_of(&readable),
                &key_file,
                format!("RADARR_API_KEY_FILE {missing}: No such"),
            ),
        ] {
            let failed = exit(&["--config", config], env);
            assert_eq!(failed.code, ExitCode::FAILURE);
            assert_eq!(failed.err.lines().count(), 1, "{}", failed.err);
            assert!(
                failed
                    .err
                    .starts_with(&format!("radarr-mcp: cannot read {expected}")),
                "{}",
                failed.err
            );
        }
    }

    /// The server `args` and `env` configure.
    fn server(args: &[&str], env: &MapEnv) -> super::Server {
        let mut err = Vec::new();
        match start(&argv(args), env, None, &mut Vec::new(), &mut err) {
            Startup::Serve(server) => *server,
            Startup::Exit(code) => panic!("{code:?}: {}", String::from_utf8_lossy(&err)),
        }
    }

    #[test]
    fn an_invalid_configured_log_level_warns_once_and_logs_at_info() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.toml");
        std::fs::write(&config, "[log]\nlevel = \"loud\"\n").unwrap();
        let env = MapEnv::new().with("RADARR_API_KEY", "test-key");
        let server = server(&["--config", config.to_str().unwrap()], &env);

        let log = startup_log(server.logging, server.read_only);

        let warnings: Vec<&str> = log
            .lines()
            .filter(|line| line.contains("invalid log.level"))
            .collect();
        assert_eq!(warnings.len(), 1, "{log}");
        assert!(warnings[0].contains("WARN"), "{log}");
        assert!(log.contains("radarr-mcp starting"), "logs at info: {log}");
    }

    #[test]
    fn rust_log_from_the_environment_wins_over_the_flags() {
        let env = MapEnv::new()
            .with("RADARR_API_KEY", "test-key")
            .with("RUST_LOG", "radarr_mcp=info");
        let config = empty_config();
        let server = server(&["-q", "--config", path_of(&config)], &env);
        let log = startup_log(server.logging, server.read_only);
        assert!(log.contains("radarr-mcp starting"), "{log}");
    }

    #[test]
    fn an_unparsable_rust_log_warns_once_at_every_level() {
        let env = MapEnv::new()
            .with("RADARR_API_KEY", "test-key")
            .with("RUST_LOG", "=[bad");
        let config = empty_config();
        for flags in [&[][..], &["-q"], &["-v"]] {
            let mut args = vec!["--config", path_of(&config)];
            args.extend(flags);
            let mut err = Vec::new();
            let Startup::Serve(_) = start(&argv(&args), &env, None, &mut Vec::new(), &mut err)
            else {
                panic!("{flags:?} started no server");
            };
            assert_eq!(
                String::from_utf8(err).unwrap(),
                "radarr-mcp: warning: RUST_LOG does not parse; ignoring it: \
                 invalid filter directive\n",
                "{flags:?}"
            );
        }
    }

    #[test]
    fn a_log_subscriber_already_installed_fails_instead_of_panicking() {
        let env = MapEnv::new().with("RADARR_API_KEY", "test-key");
        let config = empty_config();
        let server = server(&["--config", path_of(&config)], &env);
        // Whether this or an earlier test installed it, one is now in place.
        let _installed =
            tracing::subscriber::set_global_default(tracing::subscriber::NoSubscriber::new());
        assert_eq!(server.serve(), ExitCode::FAILURE);
    }

    #[test]
    fn the_read_only_flag_reaches_the_server() {
        let env = MapEnv::new().with("RADARR_API_KEY", "test-key");
        let config = empty_config();
        let server = server(&["--read-only", "--config", path_of(&config)], &env);
        assert!(server.read_only);
    }
}
