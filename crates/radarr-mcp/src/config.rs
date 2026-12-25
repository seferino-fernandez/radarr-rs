//! Server configuration: the core client configuration and MCP-specific settings.
//!
//! [`ServerConfig`] embeds the core [`Config`] and adds an [`McpConfig`] for
//! the MCP server's tool behaviour. The core loader reads `config.toml` once
//! and passes its `[mcp]` table through untouched; this module deserializes
//! that table and applies the `RADARR_MCP_*` variables above it.

use radarr_core::env::{Env, env_non_empty, env_non_empty_u64};
use radarr_core::{Config, ConfigError, ConfigOverrides};
use serde::Deserialize;

const ENV_MCP_MAX_RESPONSE_BYTES: &str = "RADARR_MCP_MAX_RESPONSE_BYTES";
const ENV_MCP_READ_ONLY: &str = "RADARR_MCP_READ_ONLY";
const ENV_MCP_CONFIRM_DESTRUCTIVE: &str = "RADARR_MCP_CONFIRM_DESTRUCTIVE";

/// Default cap on serialized tool-result size: 64 KiB, which keeps a single
/// result from flooding the model's context.
const DEFAULT_MAX_RESPONSE_BYTES: usize = 65_536;

/// Whether a destructive tool asks the client for confirmation first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ConfirmDestructive {
    /// Confirms when the client supports form elicitation, otherwise runs.
    #[default]
    Auto,
    /// Confirms when the client supports form elicitation, otherwise refuses
    /// to run the tool.
    Require,
    /// Never confirms.
    Off,
}

impl ConfirmDestructive {
    fn parse_env(raw: &str) -> Result<Self, ConfigError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "require" => Ok(Self::Require),
            "off" => Ok(Self::Off),
            _ => Err(ConfigError::InvalidEnv {
                name: ENV_MCP_CONFIRM_DESTRUCTIVE,
                reason: "expected auto, require or off",
            }),
        }
    }
}

/// MCP-server-specific settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct McpConfig {
    /// Maximum serialized size (bytes) of a tool result. A larger result is
    /// replaced with a `response_too_large` error, and a larger error is cut to
    /// fit.
    pub max_response_bytes: usize,
    /// Whether destructive tools ask the client for confirmation first.
    pub confirm_destructive: ConfirmDestructive,
    /// Whether only tools explicitly annotated as read-only are exposed and run.
    pub read_only: bool,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
            confirm_destructive: ConfirmDestructive::default(),
            read_only: false,
        }
    }
}

/// Full server configuration.
#[derive(Debug, Clone, Default)]
pub(crate) struct ServerConfig {
    /// Upstream API client config.
    pub core: Config,
    /// MCP server settings.
    pub mcp: McpConfig,
}

impl ServerConfig {
    /// Loads the core config and `[mcp]` from the overridden path (or default), then
    /// the variables `env` holds above them.
    pub(crate) fn load_with_env(
        overrides: ConfigOverrides,
        env: &impl Env,
    ) -> Result<Self, radarr_core::Error> {
        let core = Config::load_with_env(overrides, env)?;
        let mut mcp = match core.extension("mcp") {
            Some(table) => table
                .clone()
                .try_into::<McpConfig>()
                .map_err(|error| ConfigError::extension("mcp", &error))?,
            None => McpConfig::default(),
        };
        apply_mcp_env(&mut mcp, env)?;
        Ok(Self { core, mcp })
    }
}

fn apply_mcp_env(mcp: &mut McpConfig, env: &impl Env) -> Result<(), ConfigError> {
    if let Some(val) = env_non_empty_u64(env, ENV_MCP_MAX_RESPONSE_BYTES)? {
        // Saturate rather than truncate on 32-bit targets: an absurdly large cap
        // becomes effectively unbounded.
        mcp.max_response_bytes = usize::try_from(val).unwrap_or(usize::MAX);
    }
    if let Some(raw) = env_non_empty(env, ENV_MCP_CONFIRM_DESTRUCTIVE) {
        mcp.confirm_destructive = ConfirmDestructive::parse_env(&raw)?;
    }
    if let Some(raw) = env_non_empty(env, ENV_MCP_READ_ONLY) {
        mcp.read_only =
            raw.trim()
                .parse::<bool>()
                .map_err(|_not_a_bool| ConfigError::InvalidEnv {
                    name: ENV_MCP_READ_ONLY,
                    reason: "expected true or false",
                })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use radarr_core::Error;
    use radarr_core::env::MapEnv;

    /// Loads `contents` as the config file with `env`.
    fn load(contents: &str, env: &MapEnv) -> Result<ServerConfig, Error> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("config.toml");
        std::fs::write(&path, contents)?;
        let overrides = ConfigOverrides {
            config_path: Some(path),
            ..ConfigOverrides::default()
        };
        ServerConfig::load_with_env(overrides, env)
    }

    fn invalid_env_name(err: &Error) -> &'static str {
        let Error::Config(ConfigError::InvalidEnv { name, .. }) = err else {
            panic!("expected InvalidEnv, got {err:?}");
        };
        name
    }

    #[test]
    fn mcp_table_is_read_from_the_core_config_file() {
        let config = load(
            "[mcp]\nmax_response_bytes = 2048\nconfirm_destructive = \"off\"\nread_only = true\n",
            &MapEnv::new(),
        )
        .unwrap();
        assert_eq!(config.mcp.max_response_bytes, 2048);
        assert_eq!(config.mcp.confirm_destructive, ConfirmDestructive::Off);
        assert!(config.mcp.read_only);
    }

    #[test]
    fn confirm_destructive_require_parses_and_a_boolean_is_rejected() {
        let config = load("[mcp]\nconfirm_destructive = \"require\"\n", &MapEnv::new()).unwrap();
        assert_eq!(config.mcp.confirm_destructive, ConfirmDestructive::Require);

        let err = load("[mcp]\nconfirm_destructive = true\n", &MapEnv::new()).unwrap_err();
        assert!(
            matches!(
                err,
                Error::Config(ConfigError::InvalidExtension { table: "mcp", .. })
            ),
            "{err:?}"
        );
    }

    #[test]
    fn unknown_mcp_key_is_rejected_without_its_value() {
        let err = load(
            "api_key = \"mcp-leak-key-5c3d\"\n[mcp]\nconfirm = \"mcp-leak-value-9e0a\"\n",
            &MapEnv::new(),
        )
        .unwrap_err();
        let rendered = format!("{err} {err:?}");
        assert!(rendered.contains("confirm"), "{rendered}");
        assert!(!rendered.contains("mcp-leak-key-5c3d"), "{rendered}");
        assert!(!rendered.contains("mcp-leak-value-9e0a"), "{rendered}");
    }

    #[test]
    fn mcp_type_error_omits_the_value() {
        let err = load(
            "[mcp]\nconfirm_destructive = \"mcp-leak-value-9e0a\"\n",
            &MapEnv::new(),
        )
        .unwrap_err();
        let rendered = format!("{err} {err:?}");
        assert!(rendered.contains("[mcp]"), "{rendered}");
        assert!(!rendered.contains("mcp-leak-value-9e0a"), "{rendered}");
    }

    #[test]
    fn defaults_are_a_64_kib_budget_auto_confirmation_and_read_write() {
        let config = ServerConfig::default();
        assert_eq!(config.mcp.max_response_bytes, 65_536);
        assert_eq!(config.mcp.confirm_destructive, ConfirmDestructive::Auto);
        assert!(!config.mcp.read_only);
        assert_eq!(
            load("", &MapEnv::new()).unwrap().mcp.max_response_bytes,
            65_536
        );
    }

    #[test]
    fn env_overrides_the_mcp_table() {
        let env = MapEnv::new()
            .with("RADARR_MCP_MAX_RESPONSE_BYTES", "4096")
            .with("RADARR_MCP_CONFIRM_DESTRUCTIVE", "require")
            .with("RADARR_MCP_READ_ONLY", "false");
        let config = load(
            "[mcp]\nmax_response_bytes = 2048\nconfirm_destructive = \"off\"\nread_only = true\n",
            &env,
        )
        .unwrap();
        assert_eq!(config.mcp.max_response_bytes, 4096);
        assert_eq!(config.mcp.confirm_destructive, ConfirmDestructive::Require);
        assert!(!config.mcp.read_only);
    }

    #[test]
    fn invalid_mcp_env_values_name_the_variable() {
        for (name, value) in [
            ("RADARR_MCP_READ_ONLY", "maybe"),
            ("RADARR_MCP_CONFIRM_DESTRUCTIVE", "true"),
            ("RADARR_MCP_MAX_RESPONSE_BYTES", "lots"),
        ] {
            let err = load("", &MapEnv::new().with(name, value)).unwrap_err();
            assert_eq!(invalid_env_name(&err), name);
        }
    }

    /// Every key in `config.toml.example`, uncommented, loads with its
    /// documented default.
    #[test]
    fn the_example_file_with_every_key_uncommented_loads() {
        let example = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../config.toml.example"
        ))
        .unwrap();
        let uncommented: String = example
            .lines()
            .filter(|line| !line.starts_with("# api_key"))
            .map(|line| match line.strip_prefix("# ") {
                Some(rest) if rest.contains(" = ") => rest,
                _ => line,
            })
            .flat_map(|line| [line, "\n"])
            .collect();
        let config = load(&uncommented, &MapEnv::new()).unwrap();
        let defaults = load("", &MapEnv::new()).unwrap();
        assert_eq!(config.core.base_url, defaults.core.base_url);
        assert_eq!(config.core.http.timeout, defaults.core.http.timeout);
        assert_eq!(
            config.core.http.transfer_timeout,
            defaults.core.http.transfer_timeout
        );
        assert_eq!(config.core.log.level.as_deref(), Some("info"));
        assert_eq!(
            config.mcp.max_response_bytes,
            defaults.mcp.max_response_bytes
        );
        assert_eq!(
            config.mcp.confirm_destructive,
            defaults.mcp.confirm_destructive
        );
        assert_eq!(config.mcp.read_only, defaults.mcp.read_only);
    }
}
