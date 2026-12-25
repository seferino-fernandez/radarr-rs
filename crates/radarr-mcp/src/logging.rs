//! The server's log filter and subscriber: `RUST_LOG`, else `-v`/`-q`,
//! else the configured level, else `info`.

use tracing::Subscriber;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;

/// The filter a server logs through, the settings it ignored, and whether its
/// log lines carry ANSI colour.
pub(crate) struct Logging {
    filter: EnvFilter,
    ignored: Ignored,
    ansi: bool,
}

/// The log settings that cannot be used, to warn about once logging works.
pub(crate) struct Ignored {
    /// Why `RUST_LOG` does not parse.
    rust_log: Option<String>,
    /// The configured level, when it is not one.
    level: Option<String>,
}

impl Logging {
    /// The filter for `rust_log` (the `RUST_LOG` value) unless it is blank or
    /// does not parse, else the `-v`/`-q` level `explicit`, else the `configured` level,
    /// else `info`.
    ///
    /// A level keeps `rmcp` at `debug` or quieter: its trace events hold whole
    /// requests and results, secrets included, so only `rust_log` shows them.
    pub(crate) fn new(
        rust_log: Option<&str>,
        explicit: Option<LevelFilter>,
        configured: Option<&str>,
    ) -> Self {
        let (level, invalid) = default_level(explicit, configured);
        let rmcp_level = level.min(LevelFilter::DEBUG);
        let (parsed, unparsable) = match rust_log
            .filter(|directives| !directives.trim().is_empty())
            .map(EnvFilter::try_new)
        {
            Some(Ok(filter)) => (Some(filter), None),
            Some(Err(error)) => (None, Some(error.to_string())),
            None => (None, None),
        };
        let filter = parsed.unwrap_or_else(|| {
            EnvFilter::new(format!(
                "radarr_core={level},radarr_mcp={level},rmcp={rmcp_level}"
            ))
        });
        Self {
            filter,
            ignored: Ignored {
                rust_log: unparsable,
                level: invalid.map(str::to_owned),
            },
            ansi: false,
        }
    }

    /// Colours the log lines when they go to a terminal and `no_color` (the
    /// `NO_COLOR` value) is unset or empty.
    pub(crate) fn coloured(self, to_terminal: bool, no_color: Option<&str>) -> Self {
        Self {
            ansi: to_terminal && no_color.is_none_or(str::is_empty),
            ..self
        }
    }

    /// A subscriber writing every event the filter passes to `writer`, and
    /// the ignored settings to report once it is installed.
    pub(crate) fn subscriber<W>(self, writer: W) -> (impl Subscriber + Send + Sync, Ignored)
    where
        W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
    {
        let subscriber = tracing_subscriber::fmt()
            .with_writer(writer)
            .with_ansi(self.ansi)
            .with_env_filter(self.filter)
            .finish();
        (subscriber, self.ignored)
    }
}

/// Logs the start of a server, after warning about each `ignored` setting.
pub(crate) fn announce(ignored: &Ignored, read_only: bool) {
    if let Some(error) = &ignored.rust_log {
        tracing::warn!(%error, "RUST_LOG does not parse; ignoring it");
    }
    if let Some(level) = &ignored.level {
        tracing::warn!(level, "invalid log.level in the configuration; using info");
    }
    tracing::info!(read_only, "radarr-mcp starting");
}

/// The level when `RUST_LOG` is unset, and the configured level when it is
/// invalid and so was ignored.
fn default_level(
    explicit: Option<LevelFilter>,
    configured: Option<&str>,
) -> (LevelFilter, Option<&str>) {
    if let Some(level) = explicit {
        return (level, None);
    }
    match configured.map(|text| (text, text.trim().parse::<LevelFilter>())) {
        None => (LevelFilter::INFO, None),
        Some((_text, Ok(level))) => (level, None),
        Some((text, Err(_invalid))) => (LevelFilter::INFO, Some(text)),
    }
}

#[cfg(test)]
mod tests {
    use tracing::level_filters::LevelFilter;
    use tracing::{Level, enabled};

    use super::{Logging, default_level};
    use crate::log_capture::startup_log;

    #[test]
    fn verbosity_beats_the_configured_level_which_beats_info() {
        assert_eq!(
            default_level(Some(LevelFilter::TRACE), Some("warn")),
            (LevelFilter::TRACE, None)
        );
        assert_eq!(default_level(None, Some("warn")), (LevelFilter::WARN, None));
        assert_eq!(
            default_level(None, Some(" DEBUG ")),
            (LevelFilter::DEBUG, None)
        );
        assert_eq!(default_level(None, None), (LevelFilter::INFO, None));
    }

    #[test]
    fn an_invalid_configured_level_falls_back_to_info_and_is_reported() {
        assert_eq!(
            default_level(None, Some("loud")),
            (LevelFilter::INFO, Some("loud"))
        );
        assert_eq!(
            default_level(Some(LevelFilter::ERROR), Some("loud")),
            (LevelFilter::ERROR, None)
        );
    }

    #[test]
    fn rust_log_wins_over_every_level() {
        let log = startup_log(
            Logging::new(Some("warn"), Some(LevelFilter::TRACE), None),
            false,
        );
        assert!(!log.contains("starting"), "{log}");
    }

    #[test]
    fn only_rust_log_lets_rmcp_trace_whole_messages() {
        let traced = |rust_log| {
            let logging = Logging::new(rust_log, Some(LevelFilter::TRACE), None);
            let (subscriber, _ignored) = logging.subscriber(std::io::sink);
            tracing::subscriber::with_default(subscriber, || {
                (
                    enabled!(target: "radarr_mcp", Level::TRACE),
                    enabled!(target: "rmcp::service", Level::DEBUG),
                    enabled!(target: "rmcp::service", Level::TRACE),
                )
            })
        };
        assert_eq!(traced(None), (true, true, false));
        assert_eq!(traced(Some("rmcp=trace")), (false, true, true));
    }

    #[test]
    fn a_level_below_debug_applies_to_rmcp_too() {
        let logging = Logging::new(None, Some(LevelFilter::WARN), None);
        let (subscriber, _ignored) = logging.subscriber(std::io::sink);
        tracing::subscriber::with_default(subscriber, || {
            assert!(enabled!(target: "rmcp::service", Level::WARN));
            assert!(!enabled!(target: "rmcp::service", Level::INFO));
        });
    }

    #[test]
    fn an_unparsable_rust_log_warns_and_falls_back_to_the_levels() {
        let log = startup_log(Logging::new(Some("=[bad"), None, Some("info")), false);
        assert!(log.contains("WARN") && log.contains("RUST_LOG"), "{log}");
        assert!(log.contains("radarr-mcp starting"), "{log}");
        let valid = startup_log(Logging::new(Some("info"), None, None), false);
        assert!(!valid.contains("RUST_LOG"), "{valid}");
    }

    #[test]
    fn a_blank_rust_log_falls_back_to_the_levels() {
        for blank in ["", "  "] {
            let log = startup_log(Logging::new(Some(blank), None, None), false);
            assert!(log.contains("radarr-mcp starting"), "{blank:?}: {log}");
        }
    }

    #[test]
    fn colour_needs_a_terminal_and_no_no_color() {
        let coloured = |to_terminal, no_color| {
            let logging = Logging::new(None, None, None).coloured(to_terminal, no_color);
            startup_log(logging, false).contains('\u{1b}')
        };
        assert!(coloured(true, None));
        assert!(coloured(true, Some("")));
        assert!(!coloured(true, Some("1")));
        assert!(!coloured(false, None));
    }

    #[test]
    fn a_quiet_level_hides_the_start() {
        let log = startup_log(Logging::new(None, Some(LevelFilter::ERROR), None), false);
        assert_eq!(log, "");
    }
}
