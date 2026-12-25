//! Radarr connection settings, and with the `config` feature their loader.
//!
//! [`Config::load`] applies [`ConfigOverrides`] (typically CLI flags) above
//! `RADARR_*` environment variables, `RADARR_API_KEY_FILE`, `config.toml` and
//! built-in defaults. A config file named by an override or `RADARR_CONFIG`
//! must be readable; the default one may be missing. For the API key only the
//! winning layer is read, so a lower layer's secret file is never opened. Secret files are read at load
//! time with surrounding whitespace removed.

use std::time::Duration;

use secrecy::SecretString;

use crate::client::BaseUrl;

#[cfg(feature = "config")]
use std::collections::BTreeMap;
#[cfg(feature = "config")]
use std::path::{Path, PathBuf};

#[cfg(feature = "config")]
use secrecy::ExposeSecret;
#[cfg(feature = "config")]
use serde::Deserialize;

#[cfg(feature = "config")]
use crate::Result;
#[cfg(feature = "config")]
use crate::env::{Env, SystemEnv, env_non_empty, env_non_empty_u64};
#[cfg(feature = "config")]
use crate::error::{ConfigError, Error, redact_data_message};

/// Default limit for an ordinary request.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
/// Default limit for a download, upload or log-file read.
const DEFAULT_TRANSFER_TIMEOUT: Duration = Duration::from_secs(300);

#[cfg(feature = "config")]
const ENV_BASE_URL: &str = "RADARR_BASE_URL";
#[cfg(feature = "config")]
const ENV_LOG_LEVEL: &str = "RADARR_LOG_LEVEL";
#[cfg(feature = "config")]
const ENV_HTTP_TIMEOUT_SECS: &str = "RADARR_HTTP_TIMEOUT_SECS";
#[cfg(feature = "config")]
const ENV_HTTP_REQUEST_TIMEOUT_SECS: &str = "RADARR_HTTP_REQUEST_TIMEOUT_SECS";
#[cfg(feature = "config")]
const ENV_HTTP_CONNECT_TIMEOUT_SECS: &str = "RADARR_HTTP_CONNECT_TIMEOUT_SECS";
#[cfg(feature = "config")]
const ENV_HTTP_TRANSFER_TIMEOUT_SECS: &str = "RADARR_HTTP_TRANSFER_TIMEOUT_SECS";

/// Settings for the Radarr connection, its credentials, logging and HTTP timeouts.
///
/// # Examples
///
/// ```
/// use radarr_core::{BaseUrl, Config, SecretString};
///
/// let config = Config {
///     base_url: BaseUrl::parse("https://radarr.example.test")?,
///     api_key: Some(SecretString::from("test-key")),
///     ..Config::default()
/// };
/// assert_eq!(config.base_url.as_str(), "https://radarr.example.test/");
/// # Ok::<(), radarr_core::ConfigError>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct Config {
    /// Upstream API base URL.
    pub base_url: BaseUrl,
    /// API key sent as the `X-Api-Key` header.
    ///
    /// `None` until resolved.
    pub api_key: Option<SecretString>,
    /// Logging settings.
    pub log: LogConfig,
    /// HTTP transport timeouts.
    pub http: HttpConfig,
    /// Tables of `config.toml` that belong to a binary, such as `[mcp]`.
    #[cfg(feature = "config")]
    pub extensions: Extensions,
}

/// Logging settings, read from `RADARR_LOG_LEVEL` and the `[log]` table.
#[derive(Debug, Clone, Default)]
pub struct LogConfig {
    /// Level filter such as `trace`, `debug`, `info`, `warn` or `error`.
    ///
    /// `None` when neither `RADARR_LOG_LEVEL` nor `[log] level` sets one.
    /// Each binary validates the level and chooses its own default.
    pub level: Option<String>,
}

/// Time limits the HTTP transport applies to each request.
///
/// Opening a connection, from the name lookup to the TLS handshake, has its
/// own limit of 10 seconds. A client passed to
/// [`http_client`](crate::client::RadarrClientBuilder::http_client) uses its
/// own connect timeout instead.
#[derive(Debug, Clone)]
pub struct HttpConfig {
    /// Limit for an ordinary request, from sending it to reading its body.
    pub timeout: Duration,
    /// Limit for a download, an upload or a log-file read, which can move
    /// far more data than an ordinary request.
    pub transfer_timeout: Duration,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            timeout: DEFAULT_TIMEOUT,
            transfer_timeout: DEFAULT_TRANSFER_TIMEOUT,
        }
    }
}

/// Tables of `config.toml` that the client passes through untouched for a
/// binary to read with [`Config::extension`].
#[cfg(feature = "config")]
#[derive(Debug, Clone, Default)]
pub struct Extensions {
    tables: BTreeMap<&'static str, toml::Table>,
}

/// On-disk TOML shape. All fields optional; missing fields use defaults.
///
/// `Debug` prints `api_key` as `[REDACTED]` so the credential never reaches logs.
#[cfg(feature = "config")]
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    base_url: Option<String>,
    api_key: Option<String>,
    api_key_file: Option<String>,
    #[serde(default)]
    log: LogFile,
    #[serde(default)]
    http: HttpFile,
    mcp: Option<toml::Table>,
}

#[cfg(feature = "config")]
impl std::fmt::Debug for ConfigFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfigFile")
            .field("base_url", &self.base_url)
            .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
            .field("api_key_file", &self.api_key_file)
            .field("log", &self.log)
            .field("http", &self.http)
            .field("mcp", &self.mcp)
            .finish()
    }
}

#[cfg(feature = "config")]
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct LogFile {
    level: Option<String>,
}

#[cfg(feature = "config")]
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct HttpFile {
    timeout_secs: Option<u64>,
    transfer_timeout_secs: Option<u64>,
}

/// Explicit values that sit above every other layer, typically CLI flags.
///
/// A `Some` value wins over `RADARR_*` environment variables, `RADARR_*_FILE`
/// variables and `config.toml`. A winning `api_key` means no lower layer's
/// secret file is opened.
///
/// # Examples
///
/// ```
/// use radarr_core::env::MapEnv;
/// use radarr_core::{Config, ConfigOverrides, ExposeSecret, SecretString};
///
/// let file = tempfile::NamedTempFile::new()?;
/// let overrides = ConfigOverrides {
///     config_path: Some(file.path().to_owned()),
///     base_url: Some("https://radarr.example.test".into()),
///     api_key: Some(SecretString::from("cli-key")),
/// };
/// let env = MapEnv::new().with("RADARR_API_KEY_FILE", "/nonexistent/api-key");
/// let config = Config::load_with_env(overrides, &env)?;
/// assert_eq!(config.base_url.as_str(), "https://radarr.example.test/");
/// assert_eq!(config.api_key.as_ref().map(|key| key.expose_secret()), Some("cli-key"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "config")]
#[derive(Debug, Default, Clone)]
pub struct ConfigOverrides {
    /// Configuration file to read instead of `RADARR_CONFIG` or the default
    /// location; loading fails when it cannot be read.
    pub config_path: Option<PathBuf>,
    /// Upstream API base URL.
    pub base_url: Option<String>,
    /// API key sent as the `X-Api-Key` header.
    pub api_key: Option<SecretString>,
}

#[cfg(feature = "config")]
impl Config {
    /// Loads configuration from `overrides`, the process environment and a file.
    ///
    /// Each setting comes from the highest layer that supplies it: `overrides`,
    /// then `RADARR_*` variables, then `RADARR_API_KEY_FILE`, then
    /// `config.toml` (`api_key`, then `api_key_file`), then defaults. Only the
    /// winning API-key layer is read. A missing file at the default location is
    /// treated as empty; one named by `overrides` or `RADARR_CONFIG` must
    /// exist.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`]: [`ConfigError::ConfigFile`], naming the
    /// path, when the configuration file cannot be read, and another
    /// [`ConfigError`] when TOML is invalid or has a key outside the schema,
    /// when a `RADARR_*` variable holds an unusable value, when the winning
    /// base URL is invalid, when the winning API key is empty or whitespace,
    /// when its secret file cannot be read, or when `config.toml` supplies the
    /// key and sets both `api_key` and `api_key_file`.
    pub fn load(overrides: ConfigOverrides) -> Result<Self> {
        Self::load_with_env(overrides, &SystemEnv)
    }

    /// Loads configuration using an explicit environment source.
    ///
    /// Precedence is the same as [`Config::load`].
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`Config::load`].
    pub fn load_with_env(overrides: ConfigOverrides, env: &impl Env) -> Result<Self> {
        let text = config_text(
            explicit_config_path(overrides.config_path.as_deref(), env),
            dirs::config_dir().as_deref(),
            dirs::home_dir().as_deref(),
        )?;
        if let Some(error) = legacy_http_keys(&text) {
            return Err(Error::Config(error));
        }
        let file: ConfigFile =
            toml::from_str(&text).map_err(|e| Error::Config(toml_error(&e, &text)))?;

        check_legacy_http_env(env)?;
        let base_url = resolve_base_url(overrides.base_url, env, file.base_url)?;
        let api_key =
            Self::resolve_api_key(overrides.api_key, file.api_key, file.api_key_file, env)?;
        let timeout = seconds(env, ENV_HTTP_TIMEOUT_SECS, file.http.timeout_secs)?;
        let transfer_timeout = seconds(
            env,
            ENV_HTTP_TRANSFER_TIMEOUT_SECS,
            file.http.transfer_timeout_secs,
        )?;
        let mut extensions = Extensions::default();
        if let Some(table) = file.mcp {
            extensions.tables.insert("mcp", table);
        }

        Ok(Self {
            base_url,
            api_key,
            log: LogConfig {
                level: env_non_empty(env, ENV_LOG_LEVEL).or(file.log.level),
            },
            http: HttpConfig {
                timeout: timeout.unwrap_or(DEFAULT_TIMEOUT),
                transfer_timeout: transfer_timeout.unwrap_or(DEFAULT_TRANSFER_TIMEOUT),
            },
            extensions,
        })
    }

    /// Returns the `[name]` table of `config.toml`, which holds a binary's own settings.
    ///
    /// The client reads none of these tables; the only one the schema allows
    /// is `[mcp]`.
    ///
    /// # Examples
    ///
    /// ```
    /// use radarr_core::env::MapEnv;
    /// use radarr_core::{Config, ConfigOverrides};
    ///
    /// let dir = tempfile::tempdir()?;
    /// let path = dir.path().join("config.toml");
    /// std::fs::write(&path, "[mcp]\nread_only = true\n")?;
    /// let overrides = ConfigOverrides {
    ///     config_path: Some(path),
    ///     ..ConfigOverrides::default()
    /// };
    /// let config = Config::load_with_env(overrides, &MapEnv::new())?;
    /// let mcp = config.extension("mcp").expect("the file has an [mcp] table");
    /// assert_eq!(mcp.get("read_only").and_then(toml::Value::as_bool), Some(true));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn extension(&self, name: &str) -> Option<&toml::Table> {
        self.extensions.tables.get(name)
    }

    /// Resolves the API key from the highest layer that supplies one.
    ///
    /// A set layer decides the outcome even when its key is blank, so a blank
    /// key is reported instead of silently picking up a stale lower layer.
    fn resolve_api_key(
        override_value: Option<SecretString>,
        file_value: Option<String>,
        file_path: Option<String>,
        env: &impl Env,
    ) -> Result<Option<SecretString>> {
        if let Some(key) = override_value {
            return non_blank(key.expose_secret(), "the API key override").map(Some);
        }
        if let Some(key) = env.get("RADARR_API_KEY") {
            return non_blank(&key, "RADARR_API_KEY").map(Some);
        }
        if let Some(path) = env.get("RADARR_API_KEY_FILE") {
            return read_secret_file(&path, ENV_KEY_FILE).map(Some);
        }
        match (file_value, file_path) {
            (Some(_), Some(_)) => Err(Error::Config(ConfigError::ConflictingApiKeySources)),
            (Some(key), None) => non_blank(&key, "api_key in the config file").map(Some),
            (None, Some(path)) => read_secret_file(&path, TOML_KEY_FILE).map(Some),
            (None, None) => Ok(None),
        }
    }

    /// Selects a configuration path using argument, environment, and platform precedence.
    ///
    /// The order is explicit argument, `RADARR_CONFIG`, then
    /// [`default_config_path`] for this platform.
    pub fn resolve_config_path(path: Option<&Path>, env: &impl Env) -> Option<PathBuf> {
        explicit_config_path(path, env).or_else(|| {
            default_config_path(dirs::config_dir().as_deref(), dirs::home_dir().as_deref())
        })
    }
}

/// The configuration file the caller names: `path`, else `RADARR_CONFIG`.
#[cfg(feature = "config")]
fn explicit_config_path(path: Option<&Path>, env: &impl Env) -> Option<PathBuf> {
    path.map(Path::to_path_buf)
        .or_else(|| env_non_empty(env, "RADARR_CONFIG").map(PathBuf::from))
}

/// The contents of the `explicit` configuration file, or else of the default
/// one for `config_dir` and `home_dir`, which is empty when it is missing.
#[cfg(feature = "config")]
fn config_text(
    explicit: Option<PathBuf>,
    config_dir: Option<&Path>,
    home_dir: Option<&Path>,
) -> Result<String> {
    let may_be_missing = explicit.is_none();
    let Some(path) = explicit.or_else(|| default_config_path(config_dir, home_dir)) else {
        return Ok(String::new());
    };
    match std::fs::read_to_string(&path) {
        Err(error) if may_be_missing && is_missing(&error) => Ok(String::new()),
        read => read.map_err(|source| Error::Config(ConfigError::ConfigFile { path, source })),
    }
}

/// True when `error` means there is no file, not that it cannot be reached.
#[cfg(feature = "config")]
fn is_missing(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
    )
}

/// Returns the default `config.toml` location for the given directories.
///
/// `<config_dir>/radarr/config.toml` wins unless it is missing; otherwise the
/// path is `<home_dir>/.config/radarr/config.toml`, falling back to the
/// platform path when there is no home directory.
///
/// # Examples
///
/// ```
/// use std::path::{Path, PathBuf};
/// use radarr_core::config::default_config_path;
///
/// let path = default_config_path(Some(Path::new("/nonexistent/cfg")), Some(Path::new("/home/me")));
/// assert_eq!(path, Some(PathBuf::from("/home/me/.config/radarr/config.toml")));
/// ```
#[cfg(feature = "config")]
pub fn default_config_path(config_dir: Option<&Path>, home_dir: Option<&Path>) -> Option<PathBuf> {
    let platform = config_dir.map(|dir| dir.join("radarr").join("config.toml"));
    if platform
        .as_deref()
        .is_some_and(|path| !path.metadata().is_err_and(|error| is_missing(&error)))
    {
        return platform;
    }
    home_dir
        .map(|dir| dir.join(".config").join("radarr").join("config.toml"))
        .or(platform)
}

#[cfg(feature = "config")]
impl ConfigError {
    /// Creates the error for an extension table that does not fit a binary's settings.
    ///
    /// One example is a [`Config::extension`] table that fails to deserialize.
    ///
    /// The message keeps the parser's description but drops any value it
    /// quotes.
    pub fn extension(table: &'static str, error: &toml::de::Error) -> Self {
        Self::InvalidExtension {
            table,
            message: toml_message(error),
        }
    }
}

/// The base URL from the highest layer that sets one, validated.
///
/// An invalid `RADARR_BASE_URL` names the variable; the URL itself is never
/// quoted, since it can carry credentials.
#[cfg(feature = "config")]
fn resolve_base_url(
    override_value: Option<String>,
    env: &impl Env,
    file_value: Option<String>,
) -> Result<BaseUrl> {
    if let Some(raw) = override_value {
        return BaseUrl::parse(&raw).map_err(Error::Config);
    }
    if let Some(raw) = env_non_empty(env, ENV_BASE_URL) {
        return BaseUrl::parse_or_reason(&raw).map_err(|reason| {
            Error::Config(ConfigError::InvalidEnv {
                name: ENV_BASE_URL,
                reason,
            })
        });
    }
    file_value.map_or_else(
        || Ok(BaseUrl::default()),
        |raw| BaseUrl::parse(&raw).map_err(Error::Config),
    )
}

/// A whole number of seconds from `name`, else from the file's `file_value`.
#[cfg(feature = "config")]
fn seconds(
    env: &impl Env,
    name: &'static str,
    file_value: Option<u64>,
) -> Result<Option<Duration>> {
    let secs = env_non_empty_u64(env, name).map_err(Error::Config)?;
    Ok(secs.or(file_value).map(Duration::from_secs))
}

/// The parser's message without any value it quotes. An unknown key keeps
/// its name, which is never a value.
#[cfg(feature = "config")]
fn toml_message(err: &toml::de::Error) -> String {
    let message = err.message();
    if message.starts_with("unknown field ") {
        return message.to_owned();
    }
    redact_data_message(message).unwrap_or_else(|| message.to_owned())
}

#[cfg(feature = "config")]
fn legacy_http_keys(text: &str) -> Option<ConfigError> {
    use toml::de::{DeTable, DeValue};

    let document = DeTable::parse(text).ok()?;
    let DeValue::Table(http) = document.get_ref().get("http")?.get_ref() else {
        return None;
    };

    let mut keys: Vec<_> = http
        .iter()
        .filter_map(|(key, _)| {
            let name = key.get_ref().as_ref();
            let change = match name {
                "request_timeout_secs" => "was renamed to `timeout_secs`",
                "connect_timeout_secs" => {
                    "was removed; opening a connection is always limited to 10 seconds"
                }
                _ => return None,
            };
            Some((key.span().start, name, change))
        })
        .collect();
    keys.sort_unstable_by_key(|&(offset, _, _)| offset);

    let (line, column) = line_column(text, keys.first()?.0);
    let clauses: Vec<_> = keys
        .into_iter()
        .map(|(offset, name, change)| {
            let (key_line, _) = line_column(text, offset);
            format!("`{name}` (line {key_line}) {change}")
        })
        .collect();
    Some(ConfigError::InvalidToml {
        line,
        column,
        message: clauses.join("; "),
    })
}

#[cfg(feature = "config")]
fn check_legacy_http_env(env: &impl Env) -> Result<()> {
    for (name, reason) in [
        (
            ENV_HTTP_REQUEST_TIMEOUT_SECS,
            "renamed to RADARR_HTTP_TIMEOUT_SECS",
        ),
        (
            ENV_HTTP_CONNECT_TIMEOUT_SECS,
            "removed; opening a connection is always limited to 10 seconds",
        ),
    ] {
        if env_non_empty(env, name).is_some() {
            return Err(Error::Config(ConfigError::InvalidEnv { name, reason }));
        }
    }
    Ok(())
}

/// Describes a TOML error by the parser's message and a 1-based line and
/// column, leaving out the source excerpt that the error's `Display` quotes
/// and any value its message quotes, since the offending line or its
/// neighbours can hold the API key.
#[cfg(feature = "config")]
fn toml_error(err: &toml::de::Error, text: &str) -> ConfigError {
    let message = toml_message(err);
    let Some(span) = err.span() else {
        return ConfigError::InvalidToml {
            line: 0,
            column: 0,
            message,
        };
    };
    let (line, column) = line_column(text, span.start);
    ConfigError::InvalidToml {
        line,
        column,
        message,
    }
}

#[cfg(feature = "config")]
fn line_column(text: &str, offset: usize) -> (usize, usize) {
    let before: String = text
        .char_indices()
        .take_while(|(i, _)| *i < offset)
        .map(|(_, ch)| ch)
        .collect();
    let line = before.matches('\n').count().saturating_add(1);
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |last| last.chars().count())
        .saturating_add(1);
    (line, column)
}

/// The variable naming the API key file.
#[cfg(feature = "config")]
const ENV_KEY_FILE: SecretFileSource = SecretFileSource {
    name: "RADARR_API_KEY_FILE",
    blank_path: "RADARR_API_KEY_FILE",
    blank_contents: "the file named by RADARR_API_KEY_FILE",
};

/// The `config.toml` key naming the API key file.
#[cfg(feature = "config")]
const TOML_KEY_FILE: SecretFileSource = SecretFileSource {
    name: "api_key_file",
    blank_path: "api_key_file in the config file",
    blank_contents: "the file named by api_key_file",
};

/// How a secret file's source is named in each [`ConfigError`].
#[cfg(feature = "config")]
#[derive(Clone, Copy)]
struct SecretFileSource {
    name: &'static str,
    blank_path: &'static str,
    blank_contents: &'static str,
}

/// Trims `key` and rejects it when nothing is left, naming the layer it came from.
#[cfg(feature = "config")]
fn non_blank(key: &str, layer: &'static str) -> Result<SecretString> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err(Error::Config(ConfigError::BlankApiKey { layer }));
    }
    Ok(SecretString::from(trimmed))
}

/// Reads and trims the secret file at `path` named by `source`.
///
/// The error names `source`, and `path` when it cannot be read, but never the
/// file's contents.
#[cfg(feature = "config")]
fn read_secret_file(path: &str, source: SecretFileSource) -> Result<SecretString> {
    if path.trim().is_empty() {
        return Err(Error::Config(ConfigError::BlankApiKey {
            layer: source.blank_path,
        }));
    }
    let raw = std::fs::read_to_string(path).map_err(|err| {
        Error::Config(ConfigError::SecretFile {
            name: source.name,
            path: path.into(),
            source: err,
        })
    })?;
    non_blank(&raw, source.blank_contents)
}

#[cfg(test)]
#[cfg(feature = "config")]
mod tests {
    use super::*;
    use crate::env::MapEnv;
    use std::io::Write;
    use std::path::PathBuf;

    /// Overrides whose config path is an empty file in `dir`, so no test reads
    /// the developer's real configuration.
    fn isolated(dir: &tempfile::TempDir) -> ConfigOverrides {
        ConfigOverrides {
            config_path: Some(write_config(dir, "")),
            ..ConfigOverrides::default()
        }
    }

    fn write_config(dir: &tempfile::TempDir, contents: &str) -> PathBuf {
        let path = dir.path().join("config.toml");
        std::fs::write(&path, contents).unwrap();
        path
    }

    /// The config error's message followed by its source, if any.
    fn config_message(err: &Error) -> String {
        let Error::Config(config) = err else {
            panic!("expected a config error, got {err:?}");
        };
        match std::error::Error::source(config) {
            Some(source) => format!("{config}: {source}"),
            None => config.to_string(),
        }
    }

    /// The path and the OS error of an unreadable config file.
    fn unreadable(err: Error) -> (PathBuf, std::io::ErrorKind) {
        let Error::Config(ConfigError::ConfigFile { path, source }) = err else {
            panic!("expected ConfigFile, got {err:?}");
        };
        (path, source.kind())
    }

    #[test]
    fn an_explicit_config_file_must_be_readable() {
        let dir = tempfile::tempdir().unwrap();
        let absent = dir.path().join("absent.toml");
        let folder = dir.path().to_path_buf();
        for (path, kind) in [
            (absent, std::io::ErrorKind::NotFound),
            (folder, std::io::ErrorKind::IsADirectory),
        ] {
            let overrides = ConfigOverrides {
                config_path: Some(path.clone()),
                ..ConfigOverrides::default()
            };
            let err = Config::load_with_env(overrides, &MapEnv::new()).unwrap_err();
            assert_eq!(
                err.to_string(),
                format!("cannot read the config file {}", path.display())
            );
            assert_eq!(unreadable(err), (path.clone(), kind));

            let env = MapEnv::new().with("RADARR_CONFIG", path.to_str().unwrap());
            let from_env = Config::load_with_env(ConfigOverrides::default(), &env).unwrap_err();
            assert_eq!(unreadable(from_env), (path, kind));
        }
    }

    #[test]
    fn the_default_config_file_may_only_be_missing() {
        let dir = tempfile::tempdir().unwrap();
        let config_dir = dir.path().join("cfg");
        let home = dir.path().join("home");
        let load = || config_text(None, Some(&config_dir), Some(&home));
        assert_eq!(load().unwrap(), "");
        assert_eq!(config_text(None, None, None).unwrap(), "");

        // Nothing can exist below a file.
        std::fs::create_dir(&config_dir).unwrap();
        std::fs::write(config_dir.join("radarr"), "").unwrap();
        assert_eq!(load().unwrap(), "");

        std::fs::remove_file(config_dir.join("radarr")).unwrap();
        let path = config_dir.join("radarr").join("config.toml");
        std::fs::create_dir_all(&path).unwrap();
        assert_eq!(
            unreadable(load().unwrap_err()),
            (path.clone(), std::io::ErrorKind::IsADirectory)
        );

        std::fs::remove_dir(&path).unwrap();
        std::fs::write(&path, "base_url = \"http://localhost\"\n").unwrap();
        assert_eq!(load().unwrap(), "base_url = \"http://localhost\"\n");
    }

    /// A link to itself stands for a directory that cannot be searched,
    /// because permissions do not stop a test that runs as root.
    #[cfg(unix)]
    #[test]
    fn a_default_config_file_in_an_unsearchable_directory_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let config_dir = dir.path().join("cfg");
        std::fs::create_dir(&config_dir).unwrap();
        let folder = config_dir.join("radarr");
        std::os::unix::fs::symlink(&folder, &folder).unwrap();
        let err = config_text(None, Some(&config_dir), Some(dir.path())).unwrap_err();
        assert_eq!(unreadable(err).0, folder.join("config.toml"));
    }

    #[test]
    fn config_file_debug_redacts_api_key() {
        let file = ConfigFile {
            api_key: Some("config-file-debug-key-9b1e".into()),
            api_key_file: Some("/run/secrets/radarr".into()),
            ..ConfigFile::default()
        };
        let debug = format!("{file:?}");
        assert!(!debug.contains("config-file-debug-key-9b1e"), "{debug}");
        assert!(debug.contains(r#"api_key: Some("[REDACTED]")"#), "{debug}");
        assert!(debug.contains("/run/secrets/radarr"), "{debug}");
    }

    #[test]
    fn config_file_debug_shows_unset_api_key_as_none() {
        let debug = format!("{:?}", ConfigFile::default());
        assert!(debug.contains("api_key: None"), "{debug}");
    }

    #[test]
    fn env_api_key_beats_toml_value() {
        let dir = tempfile::tempdir().unwrap();
        let overrides = ConfigOverrides {
            config_path: Some(write_config(&dir, "api_key = \"from-toml\"\n")),
            ..ConfigOverrides::default()
        };
        let env = MapEnv::new().with("RADARR_API_KEY", "from-env");
        let config = Config::load_with_env(overrides, &env).unwrap();
        assert_eq!(config.api_key.unwrap().expose_secret(), "from-env");
    }

    #[test]
    fn toml_value_and_file_conflict_errors_when_toml_wins() {
        let dir = tempfile::tempdir().unwrap();
        let overrides = ConfigOverrides {
            config_path: Some(write_config(
                &dir,
                "api_key = \"a\"\napi_key_file = \"/nonexistent/key\"\n",
            )),
            ..ConfigOverrides::default()
        };
        let message =
            config_message(&Config::load_with_env(overrides, &MapEnv::new()).unwrap_err());
        assert!(message.contains("api_key_file"), "{message}");
    }

    #[test]
    fn flag_key_ignores_unreadable_env_key_file() {
        let dir = tempfile::tempdir().unwrap();
        let overrides = ConfigOverrides {
            api_key: Some(SecretString::from("from-flag")),
            ..isolated(&dir)
        };
        let env = MapEnv::new().with("RADARR_API_KEY_FILE", "/nonexistent/radarr-key");
        let config = Config::load_with_env(overrides, &env).unwrap();
        assert_eq!(config.api_key.unwrap().expose_secret(), "from-flag");
    }

    #[test]
    fn flag_key_ignores_toml_key_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let overrides = ConfigOverrides {
            config_path: Some(write_config(
                &dir,
                "api_key = \"a\"\napi_key_file = \"/nonexistent/key\"\n",
            )),
            base_url: None,
            api_key: Some(SecretString::from("from-flag")),
        };
        let config = Config::load_with_env(overrides, &MapEnv::new()).unwrap();
        assert_eq!(config.api_key.unwrap().expose_secret(), "from-flag");
    }

    #[test]
    fn env_key_ignores_unreadable_toml_key_file() {
        let dir = tempfile::tempdir().unwrap();
        let overrides = ConfigOverrides {
            config_path: Some(write_config(
                &dir,
                "api_key_file = \"/nonexistent/radarr-key\"\n",
            )),
            ..ConfigOverrides::default()
        };
        let env = MapEnv::new().with("RADARR_API_KEY", "from-env");
        let config = Config::load_with_env(overrides, &env).unwrap();
        assert_eq!(config.api_key.unwrap().expose_secret(), "from-env");
    }

    #[test]
    fn blank_flag_key_is_an_error_naming_the_override() {
        let dir = tempfile::tempdir().unwrap();
        let overrides = ConfigOverrides {
            api_key: Some(SecretString::from("  ")),
            ..isolated(&dir)
        };
        let env = MapEnv::new().with("RADARR_API_KEY", "lower-layer-key");
        let message = config_message(&Config::load_with_env(overrides, &env).unwrap_err());
        assert!(message.contains("API key override"), "{message}");
    }

    #[test]
    fn blank_env_key_is_an_error_naming_the_variable() {
        let dir = tempfile::tempdir().unwrap();
        let overrides = ConfigOverrides {
            config_path: Some(write_config(&dir, "api_key = \"lower-layer-key\"\n")),
            ..ConfigOverrides::default()
        };
        for blank in ["", " \t"] {
            let env = MapEnv::new().with("RADARR_API_KEY", blank);
            let message =
                config_message(&Config::load_with_env(overrides.clone(), &env).unwrap_err());
            assert!(message.contains("RADARR_API_KEY"), "{message}");
        }
    }

    #[test]
    fn blank_key_file_is_an_error_naming_the_variable() {
        let dir = tempfile::tempdir().unwrap();
        let mut file = tempfile::NamedTempFile::new().unwrap();
        write!(file, " \n\n").unwrap();
        let path = file.path().to_str().unwrap().to_owned();
        let env = MapEnv::new()
            .with("RADARR_API_KEY_FILE", path)
            .with("RADARR_BASE_URL", "https://api.example.test");
        let err = Config::load_with_env(isolated(&dir), &env).unwrap_err();
        assert!(
            matches!(
                err,
                Error::Config(ConfigError::BlankApiKey {
                    layer: "the file named by RADARR_API_KEY_FILE"
                })
            ),
            "{err:?}"
        );
    }

    #[test]
    fn blank_toml_key_is_an_error_naming_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let overrides = ConfigOverrides {
            config_path: Some(write_config(&dir, "api_key = \"   \"\n")),
            ..ConfigOverrides::default()
        };
        let message =
            config_message(&Config::load_with_env(overrides, &MapEnv::new()).unwrap_err());
        assert!(message.contains("api_key"), "{message}");
    }

    #[test]
    fn missing_env_key_file_names_the_variable_and_path() {
        let dir = tempfile::tempdir().unwrap();
        let env = MapEnv::new().with("RADARR_API_KEY_FILE", "/nonexistent/radarr-key");
        let message = config_message(&Config::load_with_env(isolated(&dir), &env).unwrap_err());
        assert!(message.contains("RADARR_API_KEY_FILE"), "{message}");
        assert!(message.contains("/nonexistent/radarr-key"), "{message}");
    }

    #[test]
    fn missing_toml_key_file_names_the_key_and_path() {
        let dir = tempfile::tempdir().unwrap();
        let overrides = ConfigOverrides {
            config_path: Some(write_config(
                &dir,
                "api_key_file = \"/nonexistent/radarr-key\"\n",
            )),
            ..ConfigOverrides::default()
        };
        let message =
            config_message(&Config::load_with_env(overrides, &MapEnv::new()).unwrap_err());
        assert!(message.contains("api_key_file"), "{message}");
        assert!(message.contains("/nonexistent/radarr-key"), "{message}");
    }

    #[test]
    fn key_file_error_omits_the_file_contents() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("key");
        std::fs::write(&path, b"unreadable-leak-key-4e2a\xff").unwrap();
        let env = MapEnv::new().with("RADARR_API_KEY_FILE", path.to_str().unwrap());
        let message = config_message(&Config::load_with_env(isolated(&dir), &env).unwrap_err());
        assert!(message.contains(path.to_str().unwrap()), "{message}");
        assert!(!message.contains("unreadable-leak-key-4e2a"), "{message}");
    }

    #[test]
    fn flag_base_url_beats_env() {
        let dir = tempfile::tempdir().unwrap();
        let overrides = ConfigOverrides {
            base_url: Some("https://flag.example.test".into()),
            ..isolated(&dir)
        };
        let env = MapEnv::new().with("RADARR_BASE_URL", "https://env.example.test");
        let config = Config::load_with_env(overrides, &env).unwrap();
        assert_eq!(config.base_url.as_str(), "https://flag.example.test/");
    }

    #[test]
    fn base_url_env_overrides_default() {
        let dir = tempfile::tempdir().unwrap();
        let env = MapEnv::new().with("RADARR_BASE_URL", "https://api.example.test");
        let config = Config::load_with_env(isolated(&dir), &env).unwrap();
        assert_eq!(config.base_url.as_str(), "https://api.example.test/");
    }

    #[test]
    fn api_key_file_is_read_and_trimmed() {
        let dir = tempfile::tempdir().unwrap();
        let mut file = tempfile::NamedTempFile::new().unwrap();
        write!(file, "  secret-key\n\n").unwrap();
        let path = file.path().to_str().unwrap().to_owned();

        let env = MapEnv::new().with("RADARR_API_KEY_FILE", path);
        let config = Config::load_with_env(isolated(&dir), &env).unwrap();
        assert_eq!(config.api_key.unwrap().expose_secret(), "secret-key");
    }

    fn load_toml_err(contents: &str) -> Error {
        let dir = tempfile::tempdir().unwrap();
        let overrides = ConfigOverrides {
            config_path: Some(write_config(&dir, contents)),
            ..ConfigOverrides::default()
        };
        Config::load_with_env(overrides, &MapEnv::new()).unwrap_err()
    }

    #[test]
    fn invalid_toml_error_omits_the_malformed_api_key_line() {
        let err = load_toml_err("api_key = \"scratch-leak-key-77aa");
        assert!(matches!(err, Error::Config(_)), "{err:?}");
        for rendered in [err.to_string(), format!("{err:?}")] {
            assert!(!rendered.contains("scratch-leak-key-77aa"), "{rendered}");
            assert!(rendered.contains("invalid basic string"), "{rendered}");
        }
        assert!(err.to_string().contains("line 1, column 33"), "{err}");
    }

    #[test]
    fn invalid_toml_error_omits_neighbouring_lines() {
        let err = load_toml_err(
            "api_key = \"neighbour-leak-key-31f0\"\nbase_url = \"http://radarr.example.test\n",
        );
        assert!(matches!(err, Error::Config(_)), "{err:?}");
        for rendered in [err.to_string(), format!("{err:?}")] {
            assert!(!rendered.contains("neighbour-leak-key-31f0"), "{rendered}");
            assert!(!rendered.contains("api_key"), "{rendered}");
            assert!(!rendered.contains("base_url"), "{rendered}");
            assert!(!rendered.contains("radarr.example.test"), "{rendered}");
            assert!(rendered.contains("invalid basic string"), "{rendered}");
        }
        assert!(err.to_string().contains("line 2, column 39"), "{err}");
    }

    fn load_with(contents: &str, env: &MapEnv) -> Result<Config> {
        let dir = tempfile::tempdir()?;
        let overrides = ConfigOverrides {
            config_path: Some(write_config(&dir, contents)),
            ..ConfigOverrides::default()
        };
        Config::load_with_env(overrides, env)
    }

    #[test]
    fn unparsable_timeout_env_is_an_invalid_env_error_naming_the_variable() {
        let env = MapEnv::new().with("RADARR_HTTP_TIMEOUT_SECS", "abc");
        let err = load_with("", &env).unwrap_err();
        let Error::Config(ConfigError::InvalidEnv { name, .. }) = err else {
            panic!("expected InvalidEnv, got {err:?}");
        };
        assert_eq!(name, "RADARR_HTTP_TIMEOUT_SECS");
        assert!(!err_text(&load_with("", &env).unwrap_err()).contains("abc"));
    }

    fn err_text(err: &Error) -> String {
        format!("{err} {err:?}")
    }

    #[test]
    fn unparsable_transfer_timeout_env_is_an_error_even_when_the_file_sets_it() {
        let env = MapEnv::new().with("RADARR_HTTP_TRANSFER_TIMEOUT_SECS", "-5");
        let err = load_with("[http]\ntransfer_timeout_secs = 60\n", &env).unwrap_err();
        assert!(
            matches!(
                err,
                Error::Config(ConfigError::InvalidEnv {
                    name: "RADARR_HTTP_TRANSFER_TIMEOUT_SECS",
                    ..
                })
            ),
            "{err:?}"
        );
    }

    #[test]
    fn timeouts_come_from_env_over_the_file_over_defaults() {
        let defaults = load_with("", &MapEnv::new()).unwrap();
        assert_eq!(defaults.http.timeout, Duration::from_secs(30));
        assert_eq!(defaults.http.transfer_timeout, Duration::from_secs(300));

        let file = "[http]\ntimeout_secs = 12\ntransfer_timeout_secs = 600\n";
        let from_file = load_with(file, &MapEnv::new()).unwrap();
        assert_eq!(from_file.http.timeout, Duration::from_secs(12));
        assert_eq!(from_file.http.transfer_timeout, Duration::from_secs(600));

        let env = MapEnv::new()
            .with("RADARR_HTTP_TIMEOUT_SECS", "7")
            .with("RADARR_HTTP_TRANSFER_TIMEOUT_SECS", "70");
        let from_env = load_with(file, &env).unwrap();
        assert_eq!(from_env.http.timeout, Duration::from_secs(7));
        assert_eq!(from_env.http.transfer_timeout, Duration::from_secs(70));
    }

    #[test]
    fn unknown_toml_key_is_an_error_naming_the_key_without_its_value() {
        for (contents, key) in [
            (
                "[http]\nconnect_timeout_secs = 98765\n",
                "connect_timeout_secs",
            ),
            ("api_kee = \"unknown-key-leak-6d1f\"\n", "api_kee"),
            ("[proxy]\nurl = \"unknown-key-leak-6d1f\"\n", "proxy"),
        ] {
            let err = load_with(contents, &MapEnv::new()).unwrap_err();
            assert!(
                matches!(err, Error::Config(ConfigError::InvalidToml { .. })),
                "{err:?}"
            );
            let text = err_text(&err);
            assert!(text.contains(key), "{text}");
            assert!(!text.contains("98765"), "{text}");
            assert!(!text.contains("unknown-key-leak-6d1f"), "{text}");
        }
    }

    fn assert_legacy_toml(contents: &str, expected: (usize, usize, &str)) {
        let err = load_with(contents, &MapEnv::new()).unwrap_err();
        let Error::Config(ConfigError::InvalidToml {
            line,
            column,
            message,
        }) = err
        else {
            panic!("expected InvalidToml, got {err:?}");
        };
        assert_eq!((line, column, message.as_str()), expected);
    }

    #[test]
    fn legacy_toml_keys_are_reported_in_file_order() {
        assert_legacy_toml(
            "[http]\nrequest_timeout_secs = 5\nconnect_timeout_secs = 6\n",
            (
                2,
                1,
                concat!(
                    "`request_timeout_secs` (line 2) was renamed to `timeout_secs`; ",
                    "`connect_timeout_secs` (line 3) was removed; opening a connection is always limited to 10 seconds"
                ),
            ),
        );
        assert_legacy_toml(
            "http = { request_timeout_secs = 5, connect_timeout_secs = 6 }",
            (
                1,
                10,
                concat!(
                    "`request_timeout_secs` (line 1) was renamed to `timeout_secs`; ",
                    "`connect_timeout_secs` (line 1) was removed; opening a connection is always limited to 10 seconds"
                ),
            ),
        );
        assert_legacy_toml(
            "http = { connect_timeout_secs = 6, request_timeout_secs = 5 }",
            (
                1,
                10,
                concat!(
                    "`connect_timeout_secs` (line 1) was removed; opening a connection is always limited to 10 seconds; ",
                    "`request_timeout_secs` (line 1) was renamed to `timeout_secs`"
                ),
            ),
        );
    }

    #[test]
    fn legacy_request_key_reports_its_indented_position_and_only_its_clause() {
        assert_legacy_toml(
            "[http]\n  request_timeout_secs = 5\n",
            (
                2,
                3,
                "`request_timeout_secs` (line 2) was renamed to `timeout_secs`",
            ),
        );
    }

    #[test]
    fn legacy_connect_key_reports_only_its_clause() {
        assert_legacy_toml(
            "[http]\nconnect_timeout_secs = 5\n",
            (
                2,
                1,
                "`connect_timeout_secs` (line 2) was removed; opening a connection is always limited to 10 seconds",
            ),
        );
    }

    #[test]
    fn dotted_legacy_key_reports_the_key_segment() {
        assert_legacy_toml(
            "http.request_timeout_secs = 5",
            (
                1,
                6,
                "`request_timeout_secs` (line 1) was renamed to `timeout_secs`",
            ),
        );
    }

    #[test]
    fn inline_legacy_key_reports_the_key_segment() {
        assert_legacy_toml(
            "http = { connect_timeout_secs = 5 }",
            (
                1,
                10,
                "`connect_timeout_secs` (line 1) was removed; opening a connection is always limited to 10 seconds",
            ),
        );
    }

    #[test]
    fn legacy_toml_key_precedes_unknown_field() {
        assert_legacy_toml(
            "api_kee = 1\n[http]\nrequest_timeout_secs = 5\n",
            (
                3,
                1,
                "`request_timeout_secs` (line 3) was renamed to `timeout_secs`",
            ),
        );
    }

    #[test]
    fn legacy_toml_error_omits_value_and_neighbour() {
        let err = load_with(
            "[http]\nconnect_timeout_secs = 98765\napi_key = \"legacy-neighbour-9b1f\"\n",
            &MapEnv::new(),
        )
        .unwrap_err();
        for rendered in [err.to_string(), format!("{err:?}")] {
            assert!(!rendered.contains("98765"), "{rendered}");
            assert!(!rendered.contains("legacy-neighbour-9b1f"), "{rendered}");
        }
    }

    const LEGACY_REQUEST_ENV: (&str, &str) = (
        "RADARR_HTTP_REQUEST_TIMEOUT_SECS",
        "renamed to RADARR_HTTP_TIMEOUT_SECS",
    );
    const LEGACY_CONNECT_ENV: (&str, &str) = (
        "RADARR_HTTP_CONNECT_TIMEOUT_SECS",
        "removed; opening a connection is always limited to 10 seconds",
    );
    const LEGACY_ENV_CASES: [(&str, &str); 2] = [LEGACY_REQUEST_ENV, LEGACY_CONNECT_ENV];
    const VALID_TIMEOUT_FILE: &str = "[http]\ntimeout_secs = 12\n";

    fn assert_legacy_env(err: &Error, expected: (&str, &str)) {
        let &Error::Config(ConfigError::InvalidEnv { name, reason }) = err else {
            panic!("expected InvalidEnv, got {err:?}");
        };
        assert_eq!((name, reason), expected);
    }

    #[test]
    fn legacy_request_env_names_replacement() {
        let env = MapEnv::new().with(LEGACY_REQUEST_ENV.0, "5");
        assert_legacy_env(
            &load_with(VALID_TIMEOUT_FILE, &env).unwrap_err(),
            LEGACY_REQUEST_ENV,
        );
    }

    #[test]
    fn legacy_connect_env_explains_removal() {
        let env = MapEnv::new().with(LEGACY_CONNECT_ENV.0, "5");
        assert_legacy_env(
            &load_with(VALID_TIMEOUT_FILE, &env).unwrap_err(),
            LEGACY_CONNECT_ENV,
        );
    }

    #[test]
    fn legacy_request_env_precedes_legacy_connect_env() {
        let env = MapEnv::new()
            .with(LEGACY_REQUEST_ENV.0, "5")
            .with(LEGACY_CONNECT_ENV.0, "6");
        assert_legacy_env(
            &load_with(VALID_TIMEOUT_FILE, &env).unwrap_err(),
            LEGACY_REQUEST_ENV,
        );
    }

    #[test]
    fn legacy_env_is_rejected_without_a_file() {
        for expected in LEGACY_ENV_CASES {
            let dir = tempfile::tempdir().unwrap();
            let env = MapEnv::new().with(expected.0, "5");
            let err = Config::load_with_env(isolated(&dir), &env).unwrap_err();
            assert_legacy_env(&err, expected);
        }
    }

    #[test]
    fn legacy_env_precedes_invalid_base_url() {
        let env = MapEnv::new()
            .with(LEGACY_REQUEST_ENV.0, "5")
            .with("RADARR_BASE_URL", "not a url");
        assert_legacy_env(
            &load_with(VALID_TIMEOUT_FILE, &env).unwrap_err(),
            LEGACY_REQUEST_ENV,
        );
    }

    #[test]
    fn whitespace_only_legacy_env_is_rejected() {
        for expected in LEGACY_ENV_CASES {
            let env = MapEnv::new().with(expected.0, " ");
            assert_legacy_env(&load_with(VALID_TIMEOUT_FILE, &env).unwrap_err(), expected);
        }
    }

    #[test]
    fn empty_legacy_env_is_unset() {
        for (name, _) in LEGACY_ENV_CASES {
            let env = MapEnv::new().with(name, "");
            let config = load_with(VALID_TIMEOUT_FILE, &env).unwrap();
            assert_eq!(config.http.timeout, Duration::from_secs(12), "{name}");
        }
    }

    #[test]
    fn legacy_env_errors_omit_values() {
        let sentinel = "legacy-leak-4c2e";
        for (name, _) in LEGACY_ENV_CASES {
            let env = MapEnv::new().with(name, sentinel);
            let err = load_with(VALID_TIMEOUT_FILE, &env).unwrap_err();
            for rendered in [err.to_string(), format!("{err:?}")] {
                assert!(!rendered.contains(sentinel), "{rendered}");
            }
        }
    }

    const UNKNOWN_FIELD_DIAGNOSTIC: &str = concat!(
        "invalid TOML at line 1, column 1: unknown field `api_kee`, ",
        "expected one of `base_url`, `api_key`, `api_key_file`, `log`, `http`, `mcp`"
    );

    #[test]
    fn unknown_field_diagnostic_without_legacy_keys_is_unchanged() {
        let err = load_with("api_kee = 1", &MapEnv::new()).unwrap_err();
        assert_eq!(err.to_string(), UNKNOWN_FIELD_DIAGNOSTIC);
    }

    #[test]
    fn syntax_diagnostic_precedes_legacy_toml_key() {
        let err = load_with(
            "[http]\nrequest_timeout_secs = 5\ntimeout_secs = ",
            &MapEnv::new(),
        )
        .unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid TOML at line 3, column 16: string values must be quoted, expected literal string"
        );
    }

    #[test]
    fn malformed_file_precedes_legacy_env() {
        let env = MapEnv::new().with(LEGACY_REQUEST_ENV.0, "5");
        let err = load_with("[http]\ntimeout_secs = ", &env).unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid TOML at line 2, column 16: string values must be quoted, expected literal string"
        );
    }

    #[test]
    fn file_schema_error_precedes_legacy_env() {
        let env = MapEnv::new().with(LEGACY_REQUEST_ENV.0, "5");
        let err = load_with("api_kee = 1", &env).unwrap_err();
        assert_eq!(err.to_string(), UNKNOWN_FIELD_DIAGNOSTIC);
    }

    #[test]
    fn log_level_is_none_unless_env_or_file_sets_it() {
        assert_eq!(load_with("", &MapEnv::new()).unwrap().log.level, None);
        let file = "[log]\nlevel = \"debug\"\n";
        assert_eq!(
            load_with(file, &MapEnv::new())
                .unwrap()
                .log
                .level
                .as_deref(),
            Some("debug")
        );
        let env = MapEnv::new().with("RADARR_LOG_LEVEL", "warn");
        assert_eq!(
            load_with(file, &env).unwrap().log.level.as_deref(),
            Some("warn")
        );
    }

    #[test]
    fn invalid_base_url_env_names_the_variable_without_the_url() {
        let env = MapEnv::new().with("RADARR_BASE_URL", "http://user:hunter2@radarr.test");
        let err = load_with("", &env).unwrap_err();
        assert!(
            matches!(
                err,
                Error::Config(ConfigError::InvalidEnv {
                    name: "RADARR_BASE_URL",
                    ..
                })
            ),
            "{err:?}"
        );
        assert!(!err_text(&err).contains("hunter2"), "{err}");
    }

    #[test]
    fn invalid_base_url_in_a_lower_layer_is_ignored_when_a_higher_one_wins() {
        let env = MapEnv::new().with("RADARR_BASE_URL", "https://env.example.test");
        let config = load_with("base_url = \"ftp://file.example.test\"\n", &env).unwrap();
        assert_eq!(config.base_url.as_str(), "https://env.example.test/");
    }

    #[test]
    fn mcp_table_passes_through_and_other_tables_have_no_extension() {
        let config = load_with("[mcp]\nmax_response_bytes = 2048\n", &MapEnv::new()).unwrap();
        let mcp = config.extension("mcp").unwrap();
        assert_eq!(
            mcp.get("max_response_bytes")
                .and_then(toml::Value::as_integer),
            Some(2048)
        );
        assert!(config.extension("log").is_none());
        assert!(
            load_with("", &MapEnv::new())
                .unwrap()
                .extension("mcp")
                .is_none()
        );
    }

    #[test]
    fn extension_error_drops_quoted_values() {
        let err = toml::Value::String("ext-leak-8a2c".into())
            .try_into::<u32>()
            .unwrap_err();
        let error = ConfigError::extension("mcp", &err);
        let text = format!("{error} {error:?}");
        assert!(text.contains("[mcp]"), "{text}");
        assert!(!text.contains("ext-leak-8a2c"), "{text}");
    }

    #[test]
    fn default_config_path_prefers_an_existing_platform_file() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = dir.path().join("cfg");
        let home = dir.path().join("home");
        let platform = cfg.join("radarr").join("config.toml");
        let in_home = home.join(".config").join("radarr").join("config.toml");

        assert_eq!(
            default_config_path(Some(&cfg), Some(&home)),
            Some(in_home.clone())
        );
        std::fs::create_dir_all(platform.parent().unwrap()).unwrap();
        std::fs::write(&platform, "").unwrap();
        assert_eq!(
            default_config_path(Some(&cfg), Some(&home)),
            Some(platform.clone())
        );
        assert_eq!(default_config_path(None, Some(&home)), Some(in_home));
        assert_eq!(default_config_path(Some(&cfg), None), Some(platform));
        assert_eq!(default_config_path(None, None), None);
    }
}
