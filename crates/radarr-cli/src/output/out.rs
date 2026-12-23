//! The output formats and the error a failed stdout write carries.

use std::io;

/// Output format for CLI commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum OutputFormat {
    /// Human-readable table (default).
    Table,
    /// JSON (pretty-printed).
    Json,
    /// CSV with a header row.
    Csv,
}

impl OutputFormat {
    /// The value `--output` takes for this format.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::Json => "json",
            Self::Csv => "csv",
        }
    }
}

/// A failed write to stdout. A `BrokenPipe` one (a closed downstream pipe,
/// e.g. `... | head`) is a silent exit 0 and every other one is
/// `radarr: failed writing to stdout` with exit 1.
#[derive(Debug)]
pub(crate) struct StdoutError(pub(super) io::Error);

impl StdoutError {
    /// The underlying io error.
    pub(crate) fn into_inner(self) -> io::Error {
        self.0
    }
}

impl From<io::Error> for StdoutError {
    fn from(error: io::Error) -> Self {
        Self(error)
    }
}
