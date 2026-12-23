//! [`RadarrClientBuilder`], which assembles a [`RadarrClient`] from parts.

use std::time::Duration;

use secrecy::ExposeSecret;

use super::base_url::BaseUrl;
use super::radarr_client::RadarrClient;
use super::transport::Transport;
use crate::config::HttpConfig;
use crate::error::{ConfigError, Error};
use crate::{Result, SecretString};

/// Builds a [`RadarrClient`], started by [`RadarrClient::builder`].
///
/// Only the API key is required. The base URL defaults to
/// `http://localhost:7878`, the request timeout to 30 seconds and the
/// transfer timeout, which limits downloads, uploads and log-file reads, to
/// 300 seconds.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use radarr_core::{RadarrClient, SecretString};
///
/// let client = RadarrClient::builder()
///     .base_url("http://localhost:7878")
///     .api_key(SecretString::from("test-key"))
///     .timeout(Duration::from_secs(10))
///     .build()?;
/// # drop(client);
/// # Ok::<(), radarr_core::Error>(())
/// ```
#[derive(Debug)]
#[must_use = "a builder does nothing until `build` is called"]
pub struct RadarrClientBuilder {
    base_url: std::result::Result<BaseUrl, ConfigError>,
    api_key: Option<SecretString>,
    http: HttpConfig,
    http_client: Option<reqwest::Client>,
    #[cfg(any(test, feature = "test-util"))]
    in_memory: Option<crate::testing::InMemory>,
}

impl RadarrClientBuilder {
    pub(super) fn new() -> Self {
        Self {
            base_url: Ok(BaseUrl::default()),
            api_key: None,
            http: HttpConfig::default(),
            http_client: None,
            #[cfg(any(test, feature = "test-util"))]
            in_memory: None,
        }
    }

    /// Sets the URL Radarr is reached at, keeping any path prefix.
    ///
    /// Both `http://localhost:7878` and `https://example.com/radarr` are
    /// accepted; the second keeps its `/radarr` prefix.
    ///
    /// A URL that is not an absolute `http` or `https` URL, or that carries
    /// a username or password, makes [`build`](Self::build) fail.
    pub fn base_url(mut self, base_url: impl AsRef<str>) -> Self {
        self.base_url = BaseUrl::parse(base_url.as_ref());
        self
    }

    /// Sets the base URL from an already validated [`BaseUrl`].
    #[cfg(feature = "config")]
    pub(super) fn base(mut self, base_url: BaseUrl) -> Self {
        self.base_url = Ok(base_url);
        self
    }

    /// Sets the API key, sent as the `X-Api-Key` header of every request.
    pub fn api_key(mut self, api_key: SecretString) -> Self {
        self.api_key = Some(api_key);
        self
    }

    /// Sets the limit for an ordinary request, from sending it to reading
    /// its body.
    pub const fn timeout(mut self, timeout: Duration) -> Self {
        self.http.timeout = timeout;
        self
    }

    /// Sets the limit for a download, an upload or a log-file read.
    pub const fn transfer_timeout(mut self, transfer_timeout: Duration) -> Self {
        self.http.transfer_timeout = transfer_timeout;
        self
    }

    /// Sends every request through `client` instead of one built for this
    /// [`RadarrClient`].
    ///
    /// The API key is then attached to each request as a sensitive header,
    /// and the client's own proxy, TLS, connect-timeout and User-Agent
    /// settings apply. Build `client` with
    /// `redirect(reqwest::redirect::Policy::none())`: a client that follows
    /// redirects would send the API key to whatever origin a redirect names.
    /// A 3xx response that reaches this crate is still
    /// [`Error::Redirected`].
    pub fn http_client(mut self, client: reqwest::Client) -> Self {
        self.http_client = Some(client);
        self
    }

    /// Answers every request from `transport` instead of over HTTP; see
    /// [`testing`](crate::testing).
    #[cfg(any(test, feature = "test-util"))]
    pub fn transport(mut self, transport: crate::testing::InMemory) -> Self {
        self.in_memory = Some(transport);
        self
    }

    /// Builds the client without sending any request.
    ///
    /// # Errors
    ///
    /// Returns [`Error::MissingApiKey`] when no API key was set, and
    /// [`Error::Config`] when the base URL is invalid
    /// ([`ConfigError::InvalidBaseUrl`]), the API key is blank
    /// ([`ConfigError::BlankApiKey`]) or holds characters a header cannot
    /// carry ([`ConfigError::ApiKeyNotHeaderSafe`]). Returns [`Error::Http`]
    /// when the HTTP client cannot be constructed.
    pub fn build(self) -> Result<RadarrClient> {
        let base = self.base_url?;
        let api_key = self.api_key.ok_or(Error::MissingApiKey)?;
        if api_key.expose_secret().trim().is_empty() {
            return Err(Error::Config(ConfigError::BlankApiKey {
                layer: "the API key",
            }));
        }
        #[cfg(any(test, feature = "test-util"))]
        if let Some(in_memory) = self.in_memory {
            let transport = Transport::in_memory(in_memory, base, &api_key, &self.http);
            return Ok(RadarrClient::from_parts(transport, api_key));
        }
        let transport = Transport::new(base, &api_key, &self.http, self.http_client)?;
        Ok(RadarrClient::from_parts(transport, api_key))
    }
}

#[cfg(test)]
mod tests {
    use crate::error::ConfigError;
    use crate::{Error, RadarrClient, SecretString};

    const KEY: &str = "builder-test-key-51c3";

    #[test]
    fn a_builder_without_an_api_key_is_missing_the_key() {
        let err = RadarrClient::builder()
            .build()
            .expect_err("the key is required");
        assert!(matches!(err, Error::MissingApiKey), "{err:?}");
    }

    #[test]
    fn a_blank_api_key_is_a_config_error() {
        let err = RadarrClient::builder()
            .api_key(SecretString::from("  "))
            .build()
            .expect_err("a blank key is refused");
        assert!(
            matches!(err, Error::Config(ConfigError::BlankApiKey { .. })),
            "{err:?}"
        );
        assert_eq!(err.to_string(), "the API key is empty");
    }

    #[test]
    fn an_invalid_base_url_is_a_config_error() {
        let err = RadarrClient::builder()
            .base_url("ftp://localhost")
            .api_key(SecretString::from(KEY))
            .build()
            .expect_err("only http and https are accepted");
        assert!(
            matches!(err, Error::Config(ConfigError::InvalidBaseUrl { .. })),
            "{err:?}"
        );
    }
}
