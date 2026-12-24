//! The private [`Transport`] behind [`RadarrClient`](super::RadarrClient) and
//! the public [`Request`] builder it hands out.
//!
//! A [`Request`] only describes the call as a [`RequestSpec`]; the transport
//! sends it. The transport owns the one `reqwest::Client` of a
//! `RadarrClient`, the `X-Api-Key` header, the validated base URL every
//! request path is appended to, and the request and transfer timeouts each
//! request applies. Every response status is mapped to [`Error`] here,
//! whichever backend answered.

use std::fmt;
use std::marker::PhantomData;
use std::time::{Duration, Instant};

use bytes::Bytes;
use jiff::Timestamp;
use jiff::fmt::rfc2822;
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderValue, LOCATION, RETRY_AFTER};
use reqwest::multipart::Form;
use reqwest::{Method, StatusCode};
use secrecy::ExposeSecret;
use serde::Serialize;
use serde::de::{DeserializeOwned, DeserializeSeed};
use tokio::io::{AsyncWrite, AsyncWriteExt};
use url::Url;

use super::base_url::BaseUrl;
use super::error_body::{ErrorBodyRedactor, read_capped};
use super::reply::Reply;
use super::request_spec::RequestSpec;
use crate::Result;
use crate::SecretString;
use crate::config::HttpConfig;
use crate::error::{
    ConfigError, DEFAULT_RETRY_AFTER_SECS, DeserializationError, Error, TimeoutKind,
};

/// User-Agent sent with every request.
pub(crate) const USER_AGENT: &str = concat!("radarr-rs/", env!("CARGO_PKG_VERSION"));

/// The header carrying the API key.
const API_KEY_HEADER: &str = "X-Api-Key";

/// Limit for opening a connection, the same for every request.
pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Sends requests to one Radarr instance.
///
/// Holds the backend that answers requests, the base URL, the request and
/// transfer timeouts, and the redactor that masks the key and other secrets
/// in error bodies.
pub(crate) struct Transport {
    backend: Backend,
    base: BaseUrl,
    timeout: Duration,
    transfer_timeout: Duration,
    redactor: ErrorBodyRedactor,
}

/// What answers a request.
enum Backend {
    /// Radarr over HTTP.
    ///
    /// A client built here carries the `X-Api-Key` header,
    /// the User-Agent and the connect timeout; a caller-supplied client gets
    /// the key on each request instead. The key header is marked sensitive
    /// either way, so `Debug` never prints it.
    Http {
        client: reqwest::Client,
        per_request_key: Option<HeaderValue>,
    },
    /// Canned responses, with every request recorded.
    #[cfg(any(test, feature = "test-util"))]
    InMemory(crate::testing::InMemory),
}

impl fmt::Debug for Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("Transport");
        match &self.backend {
            Backend::Http {
                client,
                per_request_key,
            } => debug
                .field("client", client)
                .field("per_request_key", per_request_key),
            #[cfg(any(test, feature = "test-util"))]
            Backend::InMemory(in_memory) => debug.field("in_memory", in_memory),
        };
        debug
            .field("base", &self.base.as_str())
            .field("timeout", &self.timeout)
            .field("transfer_timeout", &self.transfer_timeout)
            .field("redactor", &self.redactor)
            .finish()
    }
}

impl Transport {
    /// Builds the transport for `base`, sending `api_key` with every
    /// request through `http_client`, or through a client built here.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when the API key cannot be sent as a header,
    /// and [`Error::Http`] when the HTTP client cannot be constructed.
    pub(crate) fn new(
        base: BaseUrl,
        api_key: &SecretString,
        http: &HttpConfig,
        http_client: Option<reqwest::Client>,
    ) -> Result<Self> {
        let mut key = HeaderValue::from_str(api_key.expose_secret())
            .map_err(|_not_header_safe| Error::Config(ConfigError::ApiKeyNotHeaderSafe))?;
        key.set_sensitive(true);
        let (client, per_request_key) = match http_client {
            Some(client) => (client, Some(key)),
            None => (own_client(&base, key)?, None),
        };
        Ok(Self::with_backend(
            Backend::Http {
                client,
                per_request_key,
            },
            base,
            api_key,
            http,
        ))
    }

    /// Builds a transport whose requests `in_memory` records and answers.
    #[cfg(any(test, feature = "test-util"))]
    pub(crate) fn in_memory(
        in_memory: crate::testing::InMemory,
        base: BaseUrl,
        api_key: &SecretString,
        http: &HttpConfig,
    ) -> Self {
        Self::with_backend(Backend::InMemory(in_memory), base, api_key, http)
    }

    fn with_backend(
        backend: Backend,
        base: BaseUrl,
        api_key: &SecretString,
        http: &HttpConfig,
    ) -> Self {
        Self {
            backend,
            base,
            timeout: http.timeout,
            transfer_timeout: http.transfer_timeout,
            redactor: ErrorBodyRedactor::new(api_key.clone()),
        }
    }

    /// The error for an unsuccessful `reply`: [`Error::Authentication`]
    /// for a 401, [`Error::Forbidden`] for a 403, and otherwise an
    /// [`Error::Api`] with the body read only up to the error-body cap; a
    /// failure reading it is [`Error::Http`] or [`Error::Timeout`].
    pub(crate) async fn api_error(&self, reply: Reply) -> Error {
        let status = reply.status();
        if let Some(error) = access_error(status) {
            return error;
        }
        match read_capped(reply).await {
            Ok(body) => self.redactor.api_error(status, &body),
            Err(error) => Error::from(error),
        }
    }

    /// The error for `status` and a `body` already read in full, mapped as
    /// [`api_error`](Self::api_error) maps it.
    pub(crate) fn api_error_from_body(&self, status: StatusCode, body: &[u8]) -> Error {
        access_error(status).unwrap_or_else(|| self.redactor.api_error(status, body))
    }

    /// Starts a request to the route template `route`, written in full from
    /// the base URL (`"/api/v3/movie/{id}"`, `"/ping"`); each
    /// [`segment`](Request::segment) fills the next placeholder.
    ///
    /// The route names the endpoint in an [`Error::Deserialization`] and in the
    /// request's tracing span.
    pub(crate) fn request(&self, method: Method, route: &'static str) -> Request<'_> {
        Request::new(self, RequestSpec::new(method, route))
    }

    /// Starts a request to the path made of caller-supplied `segments`,
    /// labelled `"raw request"` in an [`Error::Deserialization`] and in the
    /// request's tracing span.
    pub(crate) fn raw_request<I, S>(&self, method: Method, segments: I) -> Request<'_>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        segments.into_iter().fold(
            Request::new(self, RequestSpec::raw(method)),
            |request, segment| request.segment(segment.as_ref()),
        )
    }

    /// The full URL `spec` is sent to.
    fn url(&self, spec: &RequestSpec) -> Url {
        let mut url = self.base.as_url().clone();
        spec.append_path(&mut url);
        if !spec.query().is_empty() {
            url.query_pairs_mut().extend_pairs(spec.query());
        }
        url
    }

    /// Hands `spec` with its body to the backend and returns the reply.
    async fn exchange(
        &self,
        spec: RequestSpec,
        multipart: Option<Form>,
        timeout: TimeoutKind,
    ) -> Result<Reply> {
        let url = self.url(&spec);
        match &self.backend {
            Backend::Http {
                client,
                per_request_key,
            } => {
                let limit = match timeout {
                    TimeoutKind::Transfer => self.transfer_timeout,
                    TimeoutKind::Request | TimeoutKind::Connect => self.timeout,
                };
                let mut builder = client.request(spec.method().clone(), url).timeout(limit);
                if let Some(key) = per_request_key {
                    builder = builder.header(API_KEY_HEADER, key.clone());
                }
                if let Some(form) = multipart {
                    builder = builder.multipart(form);
                } else if let Some(body) = spec.body() {
                    builder = builder
                        .header(CONTENT_TYPE, "application/json")
                        .body(body.to_string());
                }
                builder
                    .send()
                    .await
                    .map(Reply::from)
                    .map_err(|error| transport_error(timeout, error))
            }
            #[cfg(any(test, feature = "test-util"))]
            Backend::InMemory(in_memory) => {
                let (status, headers, body) = in_memory.answer(spec).into_parts();
                Ok(Reply::buffered(status, headers, url, body))
            }
        }
    }
}

/// The client a transport builds for itself, sending `key` as a default
/// header.
fn own_client(base: &BaseUrl, key: HeaderValue) -> Result<reqwest::Client> {
    let mut headers = HeaderMap::new();
    headers.insert(API_KEY_HEADER, key);
    let mut builder = reqwest::Client::builder()
        // reqwest forwards `X-Api-Key` to whatever origin a redirect names.
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(USER_AGENT)
        .default_headers(headers)
        .connect_timeout(CONNECT_TIMEOUT);
    if base.is_loopback() {
        // A proxy cannot reach the caller's own loopback interface, and
        // the API key would otherwise travel through it.
        builder = builder.no_proxy();
    }
    Ok(builder.build()?)
}

/// True for `.` and `..`, which a URL would resolve instead of sending.
fn is_dot_segment(segment: &str) -> bool {
    matches!(segment, "." | "..")
}

fn dot_segment_error() -> Error {
    Error::InvalidInput {
        field: "path",
        message: "`.` and `..` are not allowed as path segments".to_owned(),
    }
}

/// [`Error::Authentication`] for a 401 and [`Error::Forbidden`] for a 403.
fn access_error(status: StatusCode) -> Option<Error> {
    match status {
        StatusCode::UNAUTHORIZED => Some(Error::Authentication),
        StatusCode::FORBIDDEN => Some(Error::Forbidden),
        _ => None,
    }
}

/// The error for a failure of a request limited by the `kind` timeout.
///
/// A timeout while connecting stays [`TimeoutKind::Connect`].
fn transport_error(kind: TimeoutKind, error: reqwest::Error) -> Error {
    if error.is_timeout() && !error.is_connect() {
        Error::Timeout { kind }
    } else {
        Error::from(error)
    }
}

/// Builds one raw request to Radarr, started by
/// [`RadarrClient::request`](super::RadarrClient::request).
///
/// The path is appended to the base URL one percent-encoded segment at a
/// time. More segments go through [`segment`](Self::segment), and query
/// pairs through [`query`](Self::query) and its siblings. A path segment `.`
/// or `..` is reported by the finishing call as [`Error::InvalidInput`] for
/// `path`, and no request is sent.
///
/// A finishing call sends the request: [`send`](Self::send) decodes a JSON
/// body, [`send_empty`](Self::send_empty) ignores it,
/// [`send_text`](Self::send_text) and [`send_bytes`](Self::send_bytes) return
/// it as is, and [`write_to`](Self::write_to) streams it into a writer. The
/// request carries the client's API key and User-Agent. `send_text`,
/// `send_bytes`, `write_to` and any request with a
/// [`multipart`](Self::multipart) body are limited by the transfer timeout;
/// every other request by the request timeout.
///
/// # Examples
///
/// ```no_run
/// use radarr_core::{Method, RadarrClient, SecretString};
///
/// # async fn run() -> radarr_core::Result<()> {
/// let client = RadarrClient::builder()
///     .api_key(SecretString::from("test-key"))
///     .build()?;
/// let movie: serde_json::Value = client
///     .request(Method::GET, ["api", "v3", "movie"])
///     .segment(42)
///     .send()
///     .await?;
/// # Ok(())
/// # }
/// ```
#[must_use = "a Request sends nothing until a send method is awaited"]
pub struct Request<'a> {
    transport: &'a Transport,
    spec: RequestSpec,
    multipart: Option<Form>,
    not_found: Option<(&'static str, String)>,
    timeout: TimeoutKind,
    invalid_path: bool,
    invalid_body: Option<serde_json::Error>,
}

impl fmt::Debug for Request<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("transport", self.transport)
            .field("method", self.spec.method())
            .field("route", &self.spec.route())
            .field("path", &self.spec.path())
            .finish_non_exhaustive()
    }
}

impl<'a> Request<'a> {
    const fn new(transport: &'a Transport, spec: RequestSpec) -> Self {
        Self {
            transport,
            spec,
            multipart: None,
            not_found: None,
            timeout: TimeoutKind::Request,
            invalid_path: false,
            invalid_body: None,
        }
    }
}

impl Request<'_> {
    /// Records the resource identified by this typed request.
    pub(crate) fn not_found(mut self, kind: &'static str, id: impl fmt::Display) -> Self {
        self.not_found = Some((kind, id.to_string()));
        self
    }

    /// Appends one path segment, percent-encoding `/`, `?`, `#` and any other
    /// character a segment cannot carry.
    ///
    /// A segment equal to `.` or `..` is reported by the finishing call as
    /// [`Error::InvalidInput`] for `path`, and no request is sent.
    pub fn segment(mut self, segment: impl fmt::Display) -> Self {
        let segment = segment.to_string();
        self.invalid_path |= is_dot_segment(&segment);
        self.spec.push_segment(segment);
        self
    }

    /// Appends the query pair `key=value`.
    pub fn query(mut self, key: &str, value: impl fmt::Display) -> Self {
        self.spec.push_query(key, value.to_string());
        self
    }

    /// Appends the query pair `key=value` when `value` is `Some`.
    pub fn query_opt(self, key: &str, value: Option<impl fmt::Display>) -> Self {
        match value {
            Some(value) => self.query(key, value),
            None => self,
        }
    }

    /// Appends one `key=value` query pair per value, repeating `key`.
    pub fn query_each<I>(self, key: &str, values: I) -> Self
    where
        I: IntoIterator,
        I::Item: fmt::Display,
    {
        values
            .into_iter()
            .fold(self, |request, value| request.query(key, value))
    }

    /// Sends `body` serialized as JSON, replacing any earlier body.
    ///
    /// A body that cannot be serialized is reported by the finishing call as
    /// [`Error::InvalidInput`] for `body`, and no request is sent.
    pub fn json<T: Serialize + ?Sized>(mut self, body: &T) -> Self {
        self.multipart = None;
        match serde_json::to_value(body) {
            Ok(value) => {
                self.spec.set_body(Some(value));
                self.invalid_body = None;
            }
            Err(error) => {
                self.spec.set_body(None);
                self.invalid_body = Some(error);
            }
        }
        self
    }

    /// Sends `form` as a `multipart/form-data` body, replacing any earlier
    /// body, under the transfer timeout.
    pub fn multipart(mut self, form: Form) -> Self {
        self.spec.set_body(None);
        self.invalid_body = None;
        self.multipart = Some(form);
        self.timeout = TimeoutKind::Transfer;
        self
    }

    /// Sends the request and decodes the JSON response body as `T`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when the path or the JSON body is
    /// invalid, [`Error::Http`] or [`Error::Timeout`] when the request cannot
    /// be sent or its response body cannot be read, [`Error::Redirected`] for
    /// a 3xx, [`Error::RateLimited`] for HTTP 429, [`Error::Api`] for another
    /// unsuccessful response, and [`Error::Deserialization`] when the body is
    /// empty or is not a `T`.
    pub async fn send<T: DeserializeOwned>(self) -> Result<T> {
        let endpoint = self.spec.route();
        let body = self.send_for_body().await?;
        decode(&body, endpoint)
    }

    /// [`send`](Self::send), with `seed` deciding what to decode from the body.
    pub(crate) async fn send_seed<S, T>(self, seed: S) -> Result<T>
    where
        S: for<'de> DeserializeSeed<'de, Value = T>,
    {
        let endpoint = self.spec.route();
        let body = self.send_for_body().await?;
        decode_seed(&body, endpoint, seed)
    }

    /// Sends the request and ignores any response body.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when the path or the JSON body is
    /// invalid, [`Error::Http`] or [`Error::Timeout`] when the request cannot
    /// be sent, [`Error::Redirected`] for a 3xx, [`Error::RateLimited`] for
    /// HTTP 429, and [`Error::Api`] for another unsuccessful response.
    pub async fn send_empty(self) -> Result<()> {
        self.send_checked().await.map(drop)
    }

    /// Sends the request under the transfer timeout and returns the response
    /// body as text.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`send_empty`](Self::send_empty), and
    /// [`Error::Http`] or [`Error::Timeout`] when the response body cannot be
    /// read.
    pub async fn send_text(mut self) -> Result<String> {
        self.timeout = TimeoutKind::Transfer;
        let body = self.send_for_body().await?;
        Ok(String::from_utf8_lossy(&body).into_owned())
    }

    /// Sends the request under the transfer timeout and returns the raw
    /// response body.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`send_text`](Self::send_text).
    pub async fn send_bytes(mut self) -> Result<Bytes> {
        self.timeout = TimeoutKind::Transfer;
        self.send_for_body().await
    }

    /// Sends the request under the transfer timeout and streams a successful
    /// response body into `writer`, returning the number of bytes written.
    ///
    /// The body is written chunk by chunk as it arrives and never held in
    /// memory as a whole. `writer` is flushed at the end; on an error it may
    /// hold part of the body.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`send_text`](Self::send_text), and
    /// [`Error::Io`] when `writer` fails.
    pub async fn write_to<W>(mut self, writer: &mut W) -> Result<u64>
    where
        W: AsyncWrite + Unpin + ?Sized,
    {
        self.timeout = TimeoutKind::Transfer;
        let mut reply = self.send_checked().await?;
        let mut written = 0_u64;
        while let Some(chunk) = reply
            .chunk()
            .await
            .map_err(|error| transport_error(TimeoutKind::Transfer, error))?
        {
            writer.write_all(&chunk).await?;
            written = written.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
        }
        writer.flush().await?;
        Ok(written)
    }

    /// Sends the request and reads a successful response body in full.
    async fn send_for_body(self) -> Result<Bytes> {
        let kind = self.timeout;
        self.send_checked()
            .await?
            .bytes()
            .await
            .map_err(|error| transport_error(kind, error))
    }

    /// Maps a 3xx to [`Error::Redirected`], HTTP 429 to [`Error::RateLimited`],
    /// a typed by-id 404 to [`Error::NotFound`], and other unsuccessful
    /// statuses to [`Error::Api`].
    async fn send_checked(mut self) -> Result<Reply> {
        let not_found = self.not_found.take();
        let transport = self.transport;
        let reply = self.send_unchecked().await?;
        if reply.status().is_success() {
            return Ok(reply);
        }
        let status = reply.status();
        if status == StatusCode::NOT_FOUND
            && let Some((kind, id)) = not_found
        {
            return Err(Error::NotFound { kind, id });
        }
        Err(transport.api_error(reply).await)
    }

    /// Sends the request, mapping a 3xx to [`Error::Redirected`] and HTTP 429
    /// to [`Error::RateLimited`]; the caller handles every other status.
    ///
    /// Runs in a span carrying the method and the route, and emits one debug
    /// event with the status and `elapsed_ms`, or with `elapsed_ms` and the
    /// error's public message. The URL, its query and the body are never
    /// logged: a query can carry an API key.
    #[tracing::instrument(
        name = "radarr_request",
        skip_all,
        fields(method = %self.spec.method(), route = self.spec.route())
    )]
    pub(crate) async fn send_unchecked(self) -> Result<Reply> {
        let Self {
            transport,
            spec,
            multipart,
            timeout,
            invalid_path,
            invalid_body,
            ..
        } = self;
        if invalid_path {
            return Err(dot_segment_error());
        }
        if let Some(error) = invalid_body {
            return Err(Error::InvalidInput {
                field: "body",
                message: format!("cannot be serialized as JSON: {error}"),
            });
        }
        let started = Instant::now();
        let result = transport.exchange(spec, multipart, timeout).await;
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let reply = match result {
            Ok(reply) => {
                tracing::debug!(
                    status = reply.status().as_u16(),
                    elapsed_ms,
                    "request completed"
                );
                reply
            }
            Err(error) => {
                tracing::debug!(elapsed_ms, error = %error.public_message(), "request failed");
                return Err(error);
            }
        };
        if reply.status().is_redirection() {
            return Err(redirect_error(&reply));
        }
        if reply.status() == StatusCode::TOO_MANY_REQUESTS {
            return Err(Error::RateLimited {
                retry_after: retry_after(reply.headers(), Timestamp::now()),
            });
        }
        Ok(reply)
    }
}

/// Decodes a JSON response body from `endpoint` as `T`; an empty body is an
/// [`Error::Deserialization`].
pub(crate) fn decode<T: DeserializeOwned>(body: &[u8], endpoint: &'static str) -> Result<T> {
    decode_seed(body, endpoint, PhantomData)
}

/// [`decode`], with `seed` deciding what to decode.
fn decode_seed<'de, S: DeserializeSeed<'de>>(
    body: &'de [u8],
    endpoint: &'static str,
    seed: S,
) -> Result<S::Value> {
    let mut deserializer = serde_json::Deserializer::from_slice(body);
    seed.deserialize(&mut deserializer)
        .and_then(|value| deserializer.end().map(|()| value))
        .map_err(|source| deserialization(endpoint, source))
}

/// The [`Error::Deserialization`] for a serde failure at `endpoint`.
pub(crate) fn deserialization(endpoint: &'static str, source: serde_json::Error) -> Error {
    Error::Deserialization {
        endpoint,
        source: DeserializationError::from(source),
    }
}

/// The [`Error::Redirected`] for an unfollowed 3xx `reply`.
///
/// The `Location` is resolved against the request URL and loses its userinfo,
/// query string and fragment, which can carry credentials; one that does not
/// parse as a URL is dropped.
fn redirect_error(reply: &Reply) -> Error {
    let location = reply
        .headers()
        .get(LOCATION)
        .and_then(|value| {
            reply
                .url()
                .join(&String::from_utf8_lossy(value.as_bytes()))
                .ok()
        })
        .map(|mut target| {
            target.set_query(None);
            target.set_fragment(None);
            // Both fail only for a URL without a host, which has no userinfo.
            target.set_username("").unwrap_or_default();
            target.set_password(None).unwrap_or_default();
            String::from(target)
        });
    Error::Redirected {
        status: reply.status().as_u16(),
        location,
    }
}

/// The delay a 429's `Retry-After` asks for, falling back to
/// [`DEFAULT_RETRY_AFTER_SECS`] when it is missing or unreadable.
fn retry_after(headers: &HeaderMap, now: Timestamp) -> Duration {
    let seconds = headers
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| retry_after_seconds(value, now))
        .unwrap_or(DEFAULT_RETRY_AFTER_SECS);
    Duration::from_secs(seconds)
}

/// Reads a `Retry-After` value as delta-seconds or as an HTTP-date, counted
/// from `now`; a date already past is zero seconds.
fn retry_after_seconds(value: &str, now: Timestamp) -> Option<u64> {
    let value = value.trim();
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(seconds);
    }
    let date = rfc2822::DateTimeParser::new().parse_timestamp(value).ok()?;
    let ahead = date.duration_since(now).as_secs();
    Some(u64::try_from(ahead).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    use super::retry_after_seconds;

    fn fixed_now() -> Timestamp {
        "2026-11-08T12:00:00Z".parse().expect("a valid timestamp")
    }

    #[test]
    fn retry_after_reads_delta_seconds_and_http_dates() {
        let now = fixed_now();
        assert_eq!(retry_after_seconds("17", now), Some(17));
        assert_eq!(
            retry_after_seconds("Sun, 08 Nov 2026 12:00:30 GMT", now),
            Some(30)
        );
        assert_eq!(
            retry_after_seconds("Sun, 08 Nov 2026 11:59:00 GMT", now),
            Some(0)
        );
        assert_eq!(retry_after_seconds("soon", now), None);
        assert_eq!(retry_after_seconds("-5", now), None);
    }
}
