//! The [`RadarrClient`] handle and its raw request entry point.

use std::sync::Arc;

use reqwest::Method;
use tokio_util::sync::CancellationToken;

use super::builder::RadarrClientBuilder;
use super::transport::{Request, Transport};
#[cfg(feature = "config")]
use crate::Result;
#[cfg(feature = "config")]
use crate::config::Config;

/// Provides common Radarr operations through one cheaply cloneable client.
///
/// Clones share one connection pool and one set of settings. Build a client
/// with [`RadarrClient::builder`], or with [`RadarrClient::from_config`] from
/// loaded settings.
///
/// Async methods require a Tokio runtime. Dropping a mutating request future
/// may leave the server-side outcome unknown; read the resource before retrying.
#[derive(Clone)]
pub struct RadarrClient {
    transport: Arc<Transport>,
    /// Once cancelled, no further request is sent.
    cancel: Option<CancellationToken>,
}

impl std::fmt::Debug for RadarrClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The transport's key header is marked sensitive, so it prints hidden.
        f.debug_struct("RadarrClient")
            .field("transport", &self.transport)
            .finish_non_exhaustive()
    }
}

impl RadarrClient {
    /// Starts a [`RadarrClientBuilder`].
    ///
    /// # Examples
    ///
    /// ```
    /// use radarr_core::{RadarrClient, SecretString};
    ///
    /// let client = RadarrClient::builder()
    ///     .base_url("http://localhost:7878")
    ///     .api_key(SecretString::from("test-key"))
    ///     .build()?;
    /// # drop(client);
    /// # Ok::<(), radarr_core::Error>(())
    /// ```
    pub fn builder() -> RadarrClientBuilder {
        RadarrClientBuilder::new()
    }

    /// Builds a client from loaded connection settings and credentials.
    ///
    /// # Examples
    ///
    /// ```
    /// use radarr_core::{BaseUrl, Config, RadarrClient, SecretString};
    ///
    /// let config = Config {
    ///     base_url: BaseUrl::parse("http://localhost:7878")?,
    ///     api_key: Some(SecretString::from("test-key")),
    ///     ..Config::default()
    /// };
    /// let client = RadarrClient::from_config(&config)?;
    /// # drop(client);
    /// # Ok::<(), radarr_core::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the errors of [`RadarrClientBuilder::build`].
    #[cfg(feature = "config")]
    pub fn from_config(config: &Config) -> Result<Self> {
        let builder = Self::builder()
            .base(config.base_url.clone())
            .timeout(config.http.timeout)
            .transfer_timeout(config.http.transfer_timeout);
        match &config.api_key {
            Some(api_key) => builder.api_key(api_key.clone()),
            None => builder,
        }
        .build()
    }

    pub(super) fn from_transport(transport: Transport) -> Self {
        Self {
            transport: Arc::new(transport),
            cancel: None,
        }
    }

    /// Returns this client, sending no request once `token` is cancelled.
    ///
    /// A request already sent runs to its end; the next one fails with
    /// [`Error::Cancelled`](crate::Error::Cancelled) instead of being sent. A
    /// method that reads before it writes, or that sends several writes, so
    /// stops between them. Clones made before this call are not affected.
    ///
    /// # Examples
    ///
    /// ```
    /// use radarr_core::{CancellationToken, RadarrClient, SecretString};
    ///
    /// let client = RadarrClient::builder()
    ///     .api_key(SecretString::from("test-key"))
    ///     .build()?;
    /// let token = CancellationToken::new();
    /// let cancellable = client.clone().with_cancellation(token.clone());
    /// token.cancel();
    /// # drop(cancellable);
    /// # Ok::<(), radarr_core::Error>(())
    /// ```
    #[must_use]
    pub fn with_cancellation(self, token: CancellationToken) -> Self {
        Self {
            cancel: Some(token),
            ..self
        }
    }

    /// Starts a raw [`Request`] to any Radarr endpoint, at the path made of
    /// `segments`.
    ///
    /// The path is appended to the base URL, and the request carries this
    /// client's API key, User-Agent and timeouts. It reaches endpoints with
    /// and without a typed method.
    ///
    /// Each segment is percent-encoded, so `"a/b"` is one segment. A segment
    /// `.` or `..` is reported by the finishing call as
    /// [`Error::InvalidInput`](crate::Error::InvalidInput) for `path`, and no
    /// request is sent. A response that does not decode is an
    /// [`Error::Deserialization`](crate::Error::Deserialization) whose
    /// endpoint is `"raw request"`.
    ///
    /// # Examples
    ///
    /// ```
    /// use radarr_core::{Method, RadarrClient, SecretString};
    ///
    /// let client = RadarrClient::builder()
    ///     .api_key(SecretString::from("test-key"))
    ///     .build()?;
    /// let request = client.request(Method::GET, ["api", "v3", "movie"]);
    /// # drop(request);
    /// # Ok::<(), radarr_core::Error>(())
    /// ```
    pub fn request<I, S>(&self, method: Method, segments: I) -> Request<'_>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.transport
            .raw_request(method, segments)
            .cancelled_by(self.cancel.as_ref())
    }

    /// Starts a request to the static `route` of a typed method, which names
    /// the endpoint in an [`Error::Deserialization`](crate::Error::Deserialization).
    pub(crate) fn route(&self, method: Method, route: &'static str) -> Request<'_> {
        self.transport
            .request(method, route)
            .cancelled_by(self.cancel.as_ref())
    }
}
