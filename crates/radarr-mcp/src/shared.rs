use clap::{Parser, Subcommand};
use clap_verbosity_flag::Verbosity;
use radarr_core::{ConfigOverrides, SecretString};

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

    /// Logging verbosity. Default reports only errors; `-v` warn, `-vv` info,
    /// `-vvv` debug, `-vvvv` trace; `-q` silences output. When passed, overrides
    /// the configured `log.level`; `RUST_LOG` still overrides everything.
    #[command(flatten)]
    pub verbosity: Verbosity,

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
}

/// Applies `--read-only`, the one flag core configuration does not cover.
pub(crate) fn apply_read_only_flag(config: &mut ServerConfig, args: &Args) {
    if args.read_only {
        config.mcp.read_only = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use radarr_core::ExposeSecret;
    use radarr_core::env::MapEnv;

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
        let args = Args::try_parse_from([
            "radarr-mcp",
            "--config",
            "/nonexistent/radarr-mcp-config.toml",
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
