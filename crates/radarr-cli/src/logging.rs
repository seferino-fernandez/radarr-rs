//! The run's tracing subscriber: its level, filter, colour and destination.

use std::io::{self, IsTerminal, Write};
use std::str::FromStr;
use std::sync::{Arc, Mutex, PoisonError};

use clap_verbosity_flag::Verbosity;
use radarr_core::env::Env;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::fmt::writer::BoxMakeWriter;
use tracing_subscriber::util::SubscriberInitExt;

/// The level when neither `-v`/`-q`, `RADARR_LOG_LEVEL` nor `[log] level`
/// sets one.
const DEFAULT_LEVEL: LevelFilter = LevelFilter::ERROR;

/// Where a run's log lines go.
pub(crate) enum Sink {
    /// Streamed to the process's stderr as they happen.
    Stderr,
    /// Kept until the run ends, then written to its error output, so a run
    /// embedded in another process logs only where it reports errors.
    Captured(Arc<Mutex<Vec<u8>>>),
}

impl Sink {
    /// A sink that keeps the lines until [`Sink::flush_into`].
    pub(crate) fn captured() -> Self {
        Self::Captured(Arc::default())
    }

    /// Moves the kept lines to `err`; the stderr sink has none.
    pub(crate) fn flush_into(&self, err: &mut dyn Write) {
        if let Self::Captured(lines) = self {
            let lines = std::mem::take(&mut *lines.lock().unwrap_or_else(PoisonError::into_inner));
            // Nothing is left to report to when stderr itself cannot be written.
            let _unreported = err.write_all(&lines);
        }
    }

    fn writer(&self) -> (BoxMakeWriter, bool) {
        match self {
            Self::Stderr => (BoxMakeWriter::new(io::stderr), io::stderr().is_terminal()),
            Self::Captured(lines) => {
                let lines = Arc::clone(lines);
                (BoxMakeWriter::new(move || Kept(Arc::clone(&lines))), false)
            }
        }
    }
}

/// One write into a [`Sink::Captured`].
struct Kept(Arc<Mutex<Vec<u8>>>);

impl Write for Kept {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Installs the subscriber on this thread until the returned guard drops,
/// warning on `err` when the configured level is invalid or `RUST_LOG` does not
/// parse. A `RUST_LOG` in `env` that parses and is not blank overrides the
/// resolved level, and a non-empty `NO_COLOR` turns colour off.
#[must_use = "the subscriber is uninstalled when the guard drops"]
pub(crate) fn init(
    err: &mut dyn Write,
    verbosity: Verbosity,
    configured: Option<&str>,
    env: &dyn Env,
    sink: &Sink,
) -> impl Sized + use<> {
    let level = level(verbosity, configured).unwrap_or_else(|| {
        // Nothing is left to report to when stderr itself cannot be written.
        let _unreported = writeln!(
            err,
            "radarr: warning: invalid log level in RADARR_LOG_LEVEL or [log] level; using {DEFAULT_LEVEL}"
        );
        DEFAULT_LEVEL
    });
    let filter = env
        .get("RUST_LOG")
        .filter(|directives| !directives.trim().is_empty())
        .and_then(|directives| {
            EnvFilter::try_new(directives)
                .inspect_err(|error| {
                    // Nothing is left to report to when stderr itself cannot be written.
                    let _unreported = writeln!(
                        err,
                        "radarr: warning: RUST_LOG does not parse; ignoring it: {error}"
                    );
                })
                .ok()
        })
        .unwrap_or_else(|| EnvFilter::new(directives(level)));
    let (writer, is_terminal) = sink.writer();
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_ansi(ansi(is_terminal, env.get("NO_COLOR").as_deref()))
        .finish()
        .set_default()
}

/// The level: an explicit `-v`/`-q` wins, then the configured level (with
/// surrounding whitespace ignored), then [`DEFAULT_LEVEL`]. `None` when the
/// configured level decides and is invalid.
fn level(verbosity: Verbosity, configured: Option<&str>) -> Option<LevelFilter> {
    if verbosity.is_present() {
        Some(verbosity.tracing_level_filter())
    } else {
        configured.map_or(Some(DEFAULT_LEVEL), |level| {
            LevelFilter::from_str(level.trim()).ok()
        })
    }
}

/// The filter directives for the CLI's own crates at `level`.
fn directives(level: LevelFilter) -> String {
    format!("radarr_core={level},radarr_cli={level}")
}

/// Whether log lines carry ANSI colour: only on a terminal, and only when
/// `NO_COLOR` is unset or empty.
fn ansi(stderr_is_terminal: bool, no_color: Option<&str>) -> bool {
    stderr_is_terminal && no_color.is_none_or(str::is_empty)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Parser)]
    struct Flags {
        #[command(flatten)]
        verbosity: Verbosity,
    }

    fn resolve(args: &[&str], configured: Option<&str>) -> Option<String> {
        let flags = Flags::try_parse_from(args).ok()?;
        level(flags.verbosity, configured).map(|level| level.to_string())
    }

    #[test]
    fn without_a_flag_or_a_configured_level_only_errors_are_logged() {
        assert_eq!(resolve(&["t"], None).as_deref(), Some("error"));
    }

    #[test]
    fn a_configured_level_applies_without_a_flag() {
        assert_eq!(resolve(&["t"], Some("debug")).as_deref(), Some("debug"));
    }

    #[test]
    fn a_configured_level_ignores_surrounding_whitespace_and_case() {
        assert_eq!(resolve(&["t"], Some(" DEBUG ")).as_deref(), Some("debug"));
    }

    #[test]
    fn an_invalid_configured_level_is_rejected() {
        assert_eq!(resolve(&["t"], Some("loud")), None);
    }

    #[test]
    fn a_flag_overrides_the_configured_level() {
        assert_eq!(resolve(&["t", "-v"], Some("loud")).as_deref(), Some("warn"));
        assert_eq!(resolve(&["t", "-q"], Some("debug")).as_deref(), Some("off"));
    }

    #[test]
    fn the_filter_names_both_crates() {
        assert_eq!(
            directives(LevelFilter::DEBUG),
            "radarr_core=debug,radarr_cli=debug"
        );
    }

    #[test]
    fn colour_needs_a_terminal_and_no_no_color() {
        assert!(ansi(true, None));
        assert!(ansi(true, Some("")));
        assert!(!ansi(true, Some("1")));
        assert!(!ansi(false, None));
    }
}
