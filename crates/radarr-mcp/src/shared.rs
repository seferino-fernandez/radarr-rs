use clap::{ArgAction, Parser, Subcommand};
use radarr_core::{ConfigOverrides, SecretString};
use tracing::level_filters::LevelFilter;

use crate::commands::completions::CompletionShell;
use crate::config::ServerConfig;

/// CLI arguments for the MCP server.
#[derive(Parser)]
#[command(
    name = "radarr-mcp",
    about = "MCP server exposing the Radarr API",
    version
)]
pub(crate) struct Args {
    /// Optional subcommand. When omitted, the MCP server runs.
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Path to config.toml.
    #[arg(long, value_name = "PATH")]
    pub config: Option<std::path::PathBuf>,

    /// Log more than the default info level: -v for debug, -vv for trace.
    ///
    /// -v and -q override `RADARR_LOG_LEVEL` and `[log] level`; `RUST_LOG`
    /// overrides them all.
    #[arg(short, long, global = true, action = ArgAction::Count)]
    pub verbose: u8,

    /// Log nothing.
    #[arg(short, long, global = true, action = ArgAction::Count, conflicts_with = "verbose")]
    pub quiet: u8,

    /// Override the upstream base URL.
    #[arg(long)]
    pub base_url: Option<String>,

    /// Expose only read-only tools and refuse tools that modify Radarr.
    #[arg(long)]
    pub read_only: bool,

    /// Override the API key.
    #[arg(long)]
    pub api_key: Option<String>,
}

/// Subcommands for the MCP server binary.
#[derive(Subcommand)]
pub(crate) enum Command {
    /// Generate a shell completion script (bash, elvish, fish, nushell,
    /// powershell, zsh).
    Completions {
        /// Shell to generate the completion script for.
        shell: CompletionShell,
    },
    /// Generate man pages for the server and all subcommands in `OUT_DIR`.
    Man {
        /// Directory to write the generated man pages into, created when missing.
        out_dir: std::path::PathBuf,
    },
}

impl Args {
    /// Returns the flags that sit above every other configuration layer.
    pub(crate) fn config_overrides(&self) -> ConfigOverrides {
        ConfigOverrides {
            config_path: self.config.clone(),
            base_url: self.base_url.clone(),
            api_key: self.api_key.as_deref().map(SecretString::from),
        }
    }

    /// The level `-v` or `-q` asks for, `None` without either.
    pub(crate) fn log_level(&self) -> Option<LevelFilter> {
        match (self.quiet, self.verbose) {
            (0, 0) => None,
            (0, 1) => Some(LevelFilter::DEBUG),
            (0, _) => Some(LevelFilter::TRACE),
            _ => Some(LevelFilter::OFF),
        }
    }
}

/// Applies `--read-only`, the one flag core configuration does not cover.
pub(crate) fn apply_read_only_flag(config: &mut ServerConfig, args: &Args) {
    if args.read_only {
        config.mcp.read_only = true;
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use clap::CommandFactory;
    use radarr_core::ExposeSecret;
    use radarr_core::env::MapEnv;
    use tracing::Subscriber;

    use super::*;
    use crate::app::{Startup, start};

    /// The level a server started with `flags` and `env` logs at.
    fn logged_level(flags: &[&str], env: MapEnv) -> LevelFilter {
        let config = tempfile::NamedTempFile::new().unwrap();
        let argv: Vec<OsString> = ["radarr-mcp", "--config", config.path().to_str().unwrap()]
            .iter()
            .chain(flags)
            .map(OsString::from)
            .collect();
        let env = env.with("RADARR_API_KEY", "test-key");
        let mut err = Vec::new();
        let Startup::Serve(server) = start(&argv, &env, None, &mut Vec::new(), &mut err) else {
            panic!("{flags:?}: {}", String::from_utf8_lossy(&err));
        };
        let (subscriber, _invalid) = server.logging.subscriber(std::io::sink);
        subscriber.max_level_hint().unwrap()
    }

    #[test]
    fn each_verbose_flag_logs_one_level_more_than_info_and_quiet_logs_nothing() {
        for (flags, level) in [
            (&[][..], LevelFilter::INFO),
            (&["-v"], LevelFilter::DEBUG),
            (&["-vv"], LevelFilter::TRACE),
            (&["-vvvv"], LevelFilter::TRACE),
            (&["-q"], LevelFilter::OFF),
            (&["-qq"], LevelFilter::OFF),
        ] {
            assert_eq!(logged_level(flags, MapEnv::new()), level, "{flags:?}");
        }
    }

    #[test]
    fn a_flag_beats_the_configured_level_and_rust_log_beats_both() {
        let configured = MapEnv::new().with("RADARR_LOG_LEVEL", "error");
        assert_eq!(logged_level(&[], configured.clone()), LevelFilter::ERROR);
        assert_eq!(
            logged_level(&["-v"], configured.clone()),
            LevelFilter::DEBUG
        );
        assert_eq!(
            logged_level(&["-v"], configured.with("RUST_LOG", "warn")),
            LevelFilter::WARN
        );
    }

    #[test]
    fn help_names_the_level_of_each_verbosity_flag() {
        let help = Args::command().render_long_help().to_string();
        for text in ["-v for debug, -vv for trace", "Log nothing", "RUST_LOG"] {
            assert!(help.contains(text), "{text}: {help}");
        }
    }

    #[test]
    fn read_only_flag_overrides_false_env() {
        let env = MapEnv::new().with("RADARR_MCP_READ_ONLY", "false");
        let mut config = ServerConfig::load_with_env(ConfigOverrides::default(), &env).unwrap();
        let args = Args::try_parse_from(["radarr-mcp", "--read-only"]).unwrap();
        apply_read_only_flag(&mut config, &args);
        assert!(config.mcp.read_only);
    }

    #[test]
    fn connection_flags_win_without_opening_the_api_key_file() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let args = Args::try_parse_from([
            "radarr-mcp",
            "--config",
            file.path().to_str().unwrap(),
            "--base-url",
            "https://flag.example.test",
            "--api-key",
            "flag-key",
        ])
        .unwrap();
        let env = MapEnv::new()
            .with("RADARR_BASE_URL", "https://env.example.test")
            .with("RADARR_API_KEY_FILE", "/nonexistent/radarr-api-key");
        let config = ServerConfig::load_with_env(args.config_overrides(), &env).unwrap();
        assert_eq!(config.core.base_url.as_str(), "https://flag.example.test/");
        assert_eq!(config.core.api_key.unwrap().expose_secret(), "flag-key");
    }

    #[test]
    fn absent_read_only_flag_preserves_loaded_value() {
        let args = Args::try_parse_from(["radarr-mcp"]).unwrap();
        for enabled in [false, true] {
            let mut config = ServerConfig::default();
            config.mcp.read_only = enabled;
            apply_read_only_flag(&mut config, &args);
            assert_eq!(config.mcp.read_only, enabled);
        }
    }
}
