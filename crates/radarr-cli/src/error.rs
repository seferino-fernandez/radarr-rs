//! The error a command returns, its exit status and its text.

use std::borrow::Cow;
use std::error::Error as StdError;
use std::io;
use std::process::ExitCode;

use crate::input::InvalidInput;
use crate::output::StdoutError;

/// What a fallible CLI step returns.
pub(crate) type CliResult<T> = Result<T, CliError>;

/// Why a run did not end in plain success, which decides the exit status.
#[derive(Debug)]
pub(crate) enum CliError {
    /// The command's own input was unusable (exit 2).
    Usage(InvalidInput),
    /// Radarr or the client failed the request (exit 1).
    Runtime(radarr_core::Error),
    /// A local read or write failed (exit 1; a closed stdout pipe exits 0).
    Io(IoError),
    /// The command printed a result that says it failed (exit 1).
    Failed(String),
    /// The command ran and a check it reports failed (exit 3).
    CheckFailed(String),
    /// Radarr queued the work as a command that has not finished (exit 4).
    Queued(String),
    /// The person at the terminal declined a destructive command (exit 1).
    Aborted,
}

impl CliError {
    /// The process exit status for this failure.
    pub(crate) fn exit_code(&self) -> ExitCode {
        match self {
            Self::Io(_) if self.is_stdout_broken_pipe() => ExitCode::SUCCESS,
            Self::Usage(_) => ExitCode::from(2),
            Self::Runtime(_) | Self::Io(_) | Self::Failed(_) | Self::Aborted => ExitCode::FAILURE,
            Self::CheckFailed(_) => ExitCode::from(3),
            Self::Queued(_) => ExitCode::from(4),
        }
    }

    /// Whether the failure is a closed downstream pipe on stdout
    /// (`... | head`), which is a normal end of output.
    pub(crate) fn is_stdout_broken_pipe(&self) -> bool {
        matches!(self, Self::Io(error) if error.is_stdout_broken_pipe())
    }

    /// The first line of the report: the core error's public message, or the
    /// CLI's own description.
    fn headline(&self) -> Cow<'_, str> {
        match self {
            Self::Usage(error) => Cow::Owned(error.to_string()),
            Self::Runtime(error) => error.public_message(),
            Self::Io(error) => Cow::Borrowed(error.action),
            Self::Failed(message) | Self::CheckFailed(message) | Self::Queued(message) => {
                Cow::Borrowed(message)
            }
            Self::Aborted => Cow::Borrowed("aborted; nothing was sent"),
        }
    }

    /// Each cause below the headline, outermost first.
    fn causes(&self) -> Vec<String> {
        match self {
            Self::Runtime(error) => core_causes(error),
            Self::Io(error) => vec![error.source.to_string()],
            Self::Usage(_)
            | Self::Failed(_)
            | Self::CheckFailed(_)
            | Self::Queued(_)
            | Self::Aborted => Vec::new(),
        }
    }
}

/// The text written to stderr for `error`: `radarr: <headline>`, then each
/// cause once on its own line.
pub(crate) fn error_text(error: &CliError) -> String {
    let mut text = format!("radarr: {}\n", error.headline());
    for cause in error.causes() {
        text.push_str("  caused by: ");
        text.push_str(&cause);
        text.push('\n');
    }
    text
}

/// The causes below a core error. When a transport failure's public message
/// names its cause, the transport's own chain only repeats it in lower-level
/// words, so that chain is left out.
fn core_causes(error: &radarr_core::Error) -> Vec<String> {
    if matches!(error, radarr_core::Error::Http(_)) && error.public_message() != error.to_string() {
        return Vec::new();
    }
    chain(error.source())
}

/// `first` and every source below it; a core error contributes its public
/// message and the causes [`core_causes`] keeps, and a response with no body
/// nothing, since the message above it says the rest.
fn chain(first: Option<&(dyn StdError + 'static)>) -> Vec<String> {
    let mut causes = Vec::new();
    let mut next = first;
    while let Some(cause) = next {
        if let Some(core) = as_core(cause) {
            causes.push(core.public_message().into_owned());
            causes.extend(core_causes(core));
            return causes;
        }
        let answer = cause.downcast_ref::<radarr_core::ApiError>();
        if answer.is_none_or(|answer| !answer.message().trim().is_empty()) {
            causes.push(cause.to_string());
        }
        next = cause.source();
    }
    causes
}

/// `cause` as a core error, also when it is boxed.
fn as_core<'a>(cause: &'a (dyn StdError + 'static)) -> Option<&'a radarr_core::Error> {
    cause.downcast_ref::<radarr_core::Error>().or_else(|| {
        cause
            .downcast_ref::<Box<radarr_core::Error>>()
            .map(AsRef::as_ref)
    })
}

/// A failed local read or write.
#[derive(Debug)]
pub(crate) struct IoError {
    action: &'static str,
    stdout: bool,
    source: io::Error,
}

impl IoError {
    /// A failure while `action` (such as `"writing man pages"`).
    pub(crate) fn new(action: &'static str, source: io::Error) -> Self {
        Self {
            action,
            stdout: false,
            source,
        }
    }

    fn is_stdout_broken_pipe(&self) -> bool {
        self.stdout && self.source.kind() == io::ErrorKind::BrokenPipe
    }
}

impl From<StdoutError> for CliError {
    fn from(error: StdoutError) -> Self {
        Self::Io(IoError {
            action: "failed writing to stdout",
            stdout: true,
            source: error.into_inner(),
        })
    }
}

impl From<IoError> for CliError {
    fn from(error: IoError) -> Self {
        Self::Io(error)
    }
}

impl From<radarr_core::Error> for CliError {
    fn from(error: radarr_core::Error) -> Self {
        Self::Runtime(error)
    }
}

impl From<InvalidInput> for CliError {
    fn from(error: InvalidInput) -> Self {
        Self::Usage(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(error: impl Into<CliError>) -> String {
        error_text(&error.into())
    }

    #[test]
    fn exit_codes_follow_the_documented_table() {
        let codes = [
            (CliError::Usage(InvalidInput::message("bad".to_owned())), 2),
            (CliError::Runtime(radarr_core::Error::MissingApiKey), 1),
            (
                CliError::Io(IoError::new("writing", io::ErrorKind::Other.into())),
                1,
            ),
            (CliError::Failed("no answer".to_owned()), 1),
            (CliError::CheckFailed("failed".to_owned()), 3),
            (CliError::Queued("queued".to_owned()), 4),
            (CliError::Aborted, 1),
        ];
        for (error, code) in codes {
            assert_eq!(error.exit_code(), ExitCode::from(code), "{error:?}");
        }
    }

    #[test]
    fn the_readme_table_is_the_one_list_of_exit_codes() {
        let readme = include_str!("../../../README.md");
        let section = readme
            .split_once("### Exit codes")
            .map_or("", |(_, rest)| rest);
        let codes: Vec<u8> = section
            .lines()
            .skip_while(|line| !line.starts_with('|'))
            .take_while(|line| line.starts_with('|'))
            .filter_map(|line| {
                line.trim_start_matches('|')
                    .split('|')
                    .next()?
                    .trim()
                    .parse()
                    .ok()
            })
            .collect();
        assert_eq!(codes, [0, 1, 2, 3, 4]);
        let cli_readme = include_str!("../README.md");
        assert!(cli_readme.contains(
            "(https://github.com/seferino-fernandez/radarr-rs/blob/main/README.md#exit-codes)"
        ));
    }

    #[test]
    fn only_a_broken_stdout_pipe_exits_zero() {
        let stdout = CliError::from(StdoutError::from(io::Error::from(
            io::ErrorKind::BrokenPipe,
        )));
        assert!(stdout.is_stdout_broken_pipe());
        assert_eq!(stdout.exit_code(), ExitCode::SUCCESS);

        let other = CliError::from(IoError::new(
            "writing man pages",
            io::ErrorKind::BrokenPipe.into(),
        ));
        assert!(!other.is_stdout_broken_pipe());
        assert_eq!(other.exit_code(), ExitCode::FAILURE);
    }

    #[test]
    fn a_core_error_prints_its_public_message_and_what_radarr_answered() {
        let answered = |status, body| radarr_core::ApiError::new(status, body);
        assert_eq!(
            text(radarr_core::Error::NotFound {
                kind: "Movie",
                id: "7".to_owned(),
                response: answered(404, r#"{"message":"Movie with ID 7 does not exist"}"#),
            }),
            "radarr: Movie 7 not found.\n  \
             caused by: API error (404): Movie with ID 7 does not exist\n"
        );
        assert_eq!(
            text(radarr_core::Error::Forbidden(answered(403, ""))),
            "radarr: Radarr refused access to this resource (HTTP 403)\n"
        );
        assert_eq!(
            text(radarr_core::Error::Forbidden(answered(403, "blocked"))),
            "radarr: Radarr refused access to this resource (HTTP 403)\n  \
             caused by: API error (403): blocked\n"
        );
    }

    /// An error with a context line over the error that caused it.
    #[derive(Debug)]
    struct Context<E> {
        context: &'static str,
        source: E,
    }

    impl<E> std::fmt::Display for Context<E> {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(self.context)
        }
    }

    impl<E: StdError + 'static> StdError for Context<E> {
        fn source(&self) -> Option<&(dyn StdError + 'static)> {
            Some(&self.source)
        }
    }

    /// A core I/O failure whose cause is `source` under `context`.
    fn io_failure<E>(context: &'static str, source: E) -> radarr_core::Error
    where
        E: StdError + Send + Sync + 'static,
    {
        radarr_core::Error::Io(io::Error::other(Context { context, source }))
    }

    #[test]
    fn each_cause_is_printed_once_on_its_own_line() {
        let source = serde_json::from_str::<u8>("x").unwrap_err();
        let inner = Context {
            context: "parsing JSON from '-'",
            source,
        };
        let error = io_failure("parse indexer JSON", inner);
        assert_eq!(
            text(error),
            "radarr: I/O error (other error)\n  caused by: parse indexer JSON\n  caused by: parsing JSON from '-'\n  caused by: expected value at line 1 column 1\n"
        );
    }

    #[test]
    fn a_core_error_below_a_cli_error_shows_its_public_message() {
        let core = radarr_core::Error::Io(io::ErrorKind::NotFound.into());
        let error = io_failure("reading the archive", core);
        assert_eq!(
            text(error),
            "radarr: I/O error (other error)\n  caused by: reading the archive\n  caused by: I/O error (entity not found)\n  caused by: entity not found\n"
        );
    }

    #[test]
    fn an_io_failure_names_the_action_then_the_os_error() {
        assert_eq!(
            text(StdoutError::from(io::Error::from(
                io::ErrorKind::PermissionDenied
            ))),
            "radarr: failed writing to stdout\n  caused by: permission denied\n"
        );
    }

    #[test]
    fn check_and_queued_reports_are_one_line() {
        assert_eq!(
            text(CliError::CheckFailed("indexer test failed".to_owned())),
            "radarr: indexer test failed\n"
        );
        assert_eq!(
            text(CliError::Queued("queued".to_owned())),
            "radarr: queued\n"
        );
        assert_eq!(
            text(CliError::Aborted),
            "radarr: aborted; nothing was sent\n"
        );
    }
}
