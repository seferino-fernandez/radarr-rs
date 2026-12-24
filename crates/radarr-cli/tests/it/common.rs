//! Helpers shared by the integration test modules, which reach them
//! through `crate::common`: the CLI run in-process against an in-memory
//! Radarr.

use std::process::{ExitCode, ExitStatus, Output};

use assert_cmd::assert::Assert;
use radarr_core::env::MapEnv;
use radarr_core::testing::{Canned, InMemory, RequestSpec};
use radarr_core::{Method, RadarrClient, SecretString};
use tempfile::NamedTempFile;

/// The API key of every [`Radarr`]'s client.
pub(crate) const KEY: &str = "test-key";

/// An in-memory Radarr and the CLI pointed at it.
pub(crate) struct Radarr {
    server: InMemory,
    client: RadarrClient,
}

/// One finished run: its exit status and everything it wrote.
#[derive(Debug)]
pub(crate) struct Run {
    pub(crate) code: ExitCode,
    pub(crate) out: String,
    pub(crate) err: String,
}

impl Run {
    /// The standard output of a run that exited 0.
    ///
    /// # Panics
    ///
    /// Panics, showing the run, when it exited with another status.
    #[track_caller]
    pub(crate) fn success(&self) -> &str {
        assert_eq!(self.code, ExitCode::SUCCESS, "{self:?}");
        &self.out
    }

    /// The exit status as a number.
    pub(crate) fn status(&self) -> u8 {
        (0..=u8::MAX)
            .find(|code| ExitCode::from(*code) == self.code)
            .unwrap_or(u8::MAX)
    }

    /// Asserts the run exited with `code`, and returns its standard error.
    #[track_caller]
    pub(crate) fn failure(&self, code: u8) -> &str {
        assert_eq!(self.code, ExitCode::from(code), "{self:?}");
        &self.err
    }
}

impl Radarr {
    /// A Radarr with no responses queued.
    #[expect(
        clippy::expect_used,
        reason = "a fixed test key always builds a client"
    )]
    pub(crate) fn new() -> Self {
        let server = InMemory::new();
        let client = RadarrClient::builder()
            .api_key(SecretString::from(KEY))
            .transport(server.clone())
            .build()
            .expect("the test key builds a client");
        Self { server, client }
    }

    /// The in-memory server, to queue responses and read requests.
    pub(crate) const fn server(&self) -> &InMemory {
        &self.server
    }

    /// Queues `response` for `method` and `route`, a route template or a
    /// path. Returns `self` so responses can be chained.
    pub(crate) fn respond(&self, method: Method, route: &str, response: Canned) -> &Self {
        self.server.respond(method, route, response);
        self
    }

    /// Every request received so far, in arrival order.
    pub(crate) fn requests(&self) -> Vec<RequestSpec> {
        self.server.requests()
    }

    /// Runs `radarr` with `args` and an empty stdin.
    pub(crate) fn run<I, S>(&self, args: I) -> Run
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.run_with_stdin(args, "")
    }

    /// Runs `radarr` with `args`, reading `stdin`.
    pub(crate) fn run_with_stdin<I, S>(&self, args: I, stdin: &str) -> Run
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.run_from(args, stdin, false)
    }

    /// Runs `radarr` with `args` and a terminal on stdin that answers
    /// `answer`.
    pub(crate) fn run_at_terminal<I, S>(&self, args: I, answer: &str) -> Run
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.run_from(args, answer, true)
    }

    fn run_from<I, S>(&self, args: I, stdin: &str, is_terminal: bool) -> Run
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let argv: Vec<String> = std::iter::once("radarr".to_owned())
            .chain(args.into_iter().map(|arg| arg.as_ref().to_owned()))
            .collect();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = radarr_cli::run_with_client(
            argv,
            self.client.clone(),
            &mut out,
            &mut err,
            radarr_cli::Input {
                reader: &mut stdin.as_bytes(),
                is_terminal,
            },
        );
        Run {
            code,
            out: String::from_utf8_lossy(&out).into_owned(),
            err: String::from_utf8_lossy(&err).into_owned(),
        }
    }
}

/// An empty config file and an environment naming it, so no test reads a real
/// config file. The file is removed when the guard is dropped.
#[expect(clippy::expect_used, reason = "the temporary directory is writable")]
pub(crate) fn empty_config() -> (NamedTempFile, MapEnv) {
    let file = NamedTempFile::new().expect("create an empty config file");
    let env = MapEnv::new().with("RADARR_CONFIG", file.path().to_string_lossy());
    (file, env)
}

/// `radarr` run in-process with an environment holding only an empty config
/// file and a base URL on the discard port, so no test reads a real setting
/// or config file and a request that reaches the network fails fast.
pub(crate) fn radarr() -> Invocation {
    let (config, env) = empty_config();
    Invocation {
        args: vec!["radarr".to_owned()],
        env: env.with("RADARR_BASE_URL", "http://127.0.0.1:9"),
        _config: config,
    }
}

/// A `radarr` command line and its environment, run in-process by
/// [`radarr_cli::run_with_env`] and checked like an `assert_cmd` command.
pub(crate) struct Invocation {
    args: Vec<String>,
    env: MapEnv,
    _config: NamedTempFile,
}

impl Invocation {
    /// Appends `arg`.
    pub(crate) fn arg(&mut self, arg: impl AsRef<str>) -> &mut Self {
        self.args.push(arg.as_ref().to_owned());
        self
    }

    /// Appends `args`.
    pub(crate) fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.args
            .extend(args.into_iter().map(|arg| arg.as_ref().to_owned()));
        self
    }

    /// Sets the variable `key` to `value`.
    pub(crate) fn env(&mut self, key: &str, value: &str) -> &mut Self {
        self.env = std::mem::take(&mut self.env).with(key, value);
        self
    }

    /// Runs the command and returns what it wrote and its status.
    pub(crate) fn output(&self) -> Output {
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = radarr_cli::run_with_env(
            &self.args,
            &self.env,
            &mut stdout,
            &mut stderr,
            radarr_cli::Input::new(&mut "".as_bytes()),
        );
        Output {
            status: exit_status(code),
            stdout,
            stderr,
        }
    }

    /// Runs the command for `assert_cmd` checks.
    pub(crate) fn assert(&self) -> Assert {
        Assert::new(self.output())
    }
}

/// The wait status of a process that exited with `code`.
fn exit_status(code: ExitCode) -> ExitStatus {
    use std::os::unix::process::ExitStatusExt as _;
    let value = (0..=u8::MAX)
        .find(|value| ExitCode::from(*value) == code)
        .unwrap_or(u8::MAX);
    ExitStatus::from_raw(i32::from(value) << 8)
}
