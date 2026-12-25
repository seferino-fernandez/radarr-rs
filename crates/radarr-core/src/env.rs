//! Abstracts environment-variable access for configuration loading.
//!
//! Configuration loading reads every variable through an
//! [`&impl Env`](Env), so production code reads the process environment with
//! [`SystemEnv`] while tests pass an in-memory [`MapEnv`].
//!
//! [`env_non_empty`] treats an empty value as unset, and
//! [`env_non_empty_u64`] also parses it as a `u64`. Every `RADARR_*` variable
//! is read this way except `RADARR_API_KEY` and `RADARR_API_KEY_FILE`: a blank
//! value there is an error, so it cannot fall back to another key.

use std::collections::HashMap;

use crate::error::ConfigError;

/// Source of configuration environment variables.
///
/// The production impl ([`SystemEnv`]) reads from the real process
/// environment. Test fakes ([`MapEnv`]) hold an in-memory map.
pub trait Env {
    /// Returns the raw value for `key`, or `None` if unset.
    ///
    /// Mirrors `std::env::var(key).ok()`: empty strings round-trip as
    /// `Some("")`. Call sites that want to treat empty as missing should
    /// layer [`env_non_empty`] on top.
    fn get(&self, key: &str) -> Option<String>;
}

/// Reads configuration values from the process environment.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemEnv;

impl Env for SystemEnv {
    fn get(&self, key: &str) -> Option<String> {
        std::env::var(key).ok()
    }
}

/// Stores environment values in memory for deterministic configuration loading.
///
/// Missing keys return `None`, while stored empty strings remain `Some("")` to
/// match [`SystemEnv`].
///
/// # Examples
///
/// ```
/// use radarr_core::env::{Env, MapEnv};
///
/// let env = MapEnv::new().with("RADARR_BASE_URL", "https://radarr.example.test");
/// assert_eq!(env.get("RADARR_BASE_URL").as_deref(), Some("https://radarr.example.test"));
/// assert_eq!(env.get("RADARR_API_KEY"), None);
/// ```
#[derive(Debug, Default, Clone)]
pub struct MapEnv {
    vars: HashMap<String, String>,
}

impl MapEnv {
    /// Creates an empty environment map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a value and returns the map for chained setup.
    #[must_use]
    pub fn with<K, V>(mut self, key: K, value: V) -> Self
    where
        K: Into<String>,
        V: Into<String>,
    {
        self.vars.insert(key.into(), value.into());
        self
    }
}

impl Env for MapEnv {
    fn get(&self, key: &str) -> Option<String> {
        self.vars.get(key).cloned()
    }
}

/// Returns the value of `key` from `env` if it is set and non-empty.
///
/// Treats empty strings as "unset" so a `FOO=` line in a `.env` file or a
/// cleared-but-not-unset shell variable does not clobber a value coming from
/// TOML or defaults.
pub fn env_non_empty(env: &impl Env, key: &str) -> Option<String> {
    env.get(key).filter(|value| !value.is_empty())
}

/// Returns the value of `key` from `env` parsed as `u64`, if set.
///
/// Builds on [`env_non_empty`]: an unset or empty value is `Ok(None)`.
///
/// # Errors
///
/// Returns [`ConfigError::InvalidEnv`] naming `key` when the value is not a
/// whole number. The error never quotes the value.
pub fn env_non_empty_u64(env: &impl Env, key: &'static str) -> Result<Option<u64>, ConfigError> {
    env_non_empty(env, key)
        .map(|value| {
            value
                .trim()
                .parse()
                .map_err(|_not_a_number| ConfigError::InvalidEnv {
                    name: key,
                    reason: "expected a whole number",
                })
        })
        .transpose()
}
