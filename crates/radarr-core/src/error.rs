//! Error types for the `radarr-core` crate.
//!
//! All fallible operations return [`Error`](enum@Error) through the crate-level
//! [`crate::Result`] alias.

use std::borrow::Cow;
use std::fmt;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::error::Category;
use thiserror::Error;

use crate::models::MovieFileId;

/// Retry-after used for a 429 whose `Retry-After` header is missing or is
/// neither delta-seconds nor an HTTP date.
pub(crate) const DEFAULT_RETRY_AFTER_SECS: u64 = 60;

/// Kept text for a serde data error whose wording could carry body values.
const UNMATCHED_DATA_MESSAGE: &str =
    "response contained data that does not match the expected type";

/// Stands for a variant or field name left out of a decode error.
const OMITTED: &str = "********";

/// How a transport failure names each I/O error that says what went wrong.
const IO_CAUSES: [(ErrorKind, &str); 9] = [
    (ErrorKind::ConnectionRefused, "connection refused"),
    (ErrorKind::ConnectionReset, "connection reset"),
    (ErrorKind::ConnectionAborted, "connection aborted"),
    (ErrorKind::BrokenPipe, "connection closed early"),
    (ErrorKind::UnexpectedEof, "connection closed early"),
    (ErrorKind::HostUnreachable, "host unreachable"),
    (ErrorKind::NetworkUnreachable, "network unreachable"),
    (ErrorKind::NetworkDown, "network down"),
    (ErrorKind::TimedOut, "timed out"),
];

/// An unsuccessful response from Radarr: its status and its error body, as
/// Radarr sent it.
///
/// `Display` gives Radarr's own message when the body carries one (its
/// `message`, `detail` or `error.message`, or `title` on a 404), and
/// otherwise the body.
///
/// A validation body can echo the values that were submitted, secrets
/// included, so take care when logging one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    status: u16,
    message: String,
}

impl ApiError {
    /// Creates the response with `status` and the error body `message`.
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    /// Returns the HTTP status code of the response.
    pub fn status(&self) -> u16 {
        self.status
    }

    /// Returns the error body.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status = self.status;
        if let Some(message) = json_message(status, &self.message) {
            return write!(f, "API error ({status}): {message}");
        }
        if self.message.trim().is_empty() {
            return write!(f, "API error ({status})");
        }
        write!(f, "API error ({status}): {}", self.message)
    }
}

impl std::error::Error for ApiError {}

/// Radarr's own message in a JSON error `body`: `message`, `detail`,
/// `error.message`, or (on 404 only) `title`.
fn json_message(status: u16, body: &str) -> Option<String> {
    let parsed = serde_json::from_str::<serde_json::Value>(body).ok()?;
    text(parsed.get("message"))
        .or_else(|| text(parsed.get("detail")))
        .or_else(|| text(parsed.get("error").and_then(|error| error.get("message"))))
        // Radarr's not-found problem+json carries `title` ("Not Found") and no
        // `detail`. Scoped to 404 so a 400 validation body (whose useful info is
        // in `errors`) is shown whole.
        .or_else(|| text(parsed.get("title")).filter(|_| status == 404))
        .map(str::to_owned)
}

/// The text of `value`, unless it is blank.
fn text(value: Option<&serde_json::Value>) -> Option<&str> {
    value
        .and_then(serde_json::Value::as_str)
        .filter(|text| !text.trim().is_empty())
}

/// Formats the display message for an [`Error::Redirected`] variant.
fn display_redirected(status: u16, location: Option<&str>) -> String {
    match location {
        Some(location) => format!(
            "Radarr redirected the request (HTTP {status}) to {location}; \
             set base_url to the final URL"
        ),
        None => redirected_without_location(status),
    }
}

fn redirected_without_location(status: u16) -> String {
    format!("Radarr redirected the request (HTTP {status}); set base_url to the final URL")
}

/// Which limit an [`Error::Timeout`] hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TimeoutKind {
    /// Opening the connection, from the name lookup to the TLS handshake, took
    /// longer than 10 seconds, or than the connect timeout of a client passed to
    /// [`http_client`](crate::client::RadarrClientBuilder::http_client).
    Connect,
    /// An ordinary request ran past
    /// [`HttpConfig::timeout`](crate::config::HttpConfig::timeout).
    Request,
    /// A download, upload or log-file read ran past
    /// [`HttpConfig::transfer_timeout`](crate::config::HttpConfig::transfer_timeout).
    Transfer,
}

impl fmt::Display for TimeoutKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Connect => "timed out connecting to Radarr",
            Self::Request => "timed out waiting for Radarr to answer",
            Self::Transfer => "timed out transferring data to or from Radarr",
        })
    }
}

/// An invalid or conflicting configuration setting.
///
/// No message quotes a value that can carry the API key, such as a base URL or a
/// TOML line. A file that cannot be read is named by its path.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// The base URL cannot be used to reach Radarr.
    #[error("invalid base URL: {reason}")]
    InvalidBaseUrl {
        /// Why the URL was rejected.
        reason: &'static str,
    },

    /// The API key holds characters an HTTP header cannot carry.
    #[error("the API key contains characters that cannot be sent in an HTTP header")]
    ApiKeyNotHeaderSafe,

    /// `config.toml` sets both `api_key` and `api_key_file`.
    #[error("set either api_key or api_key_file, not both")]
    ConflictingApiKeySources,

    /// The config file cannot be read.
    #[error("cannot read the config file {}", path.display())]
    ConfigFile {
        /// The file that could not be read.
        path: PathBuf,
        /// The read failure.
        source: std::io::Error,
    },

    /// The API key layer that wins is set but blank.
    #[error("{layer} is empty")]
    BlankApiKey {
        /// The layer that supplied the blank key.
        layer: &'static str,
    },

    /// `config.toml` is not valid TOML for the expected shape.
    #[error("invalid TOML at line {line}, column {column}: {message}")]
    InvalidToml {
        /// One-based line of the error, or zero when unknown.
        line: usize,
        /// One-based column of the error, or zero when unknown.
        column: usize,
        /// The configuration diagnostic, without the source excerpt or quoted values.
        message: String,
    },

    /// A `RADARR_*` variable is set to a value that cannot be used.
    #[error("invalid {name}: {reason}")]
    InvalidEnv {
        /// The variable.
        name: &'static str,
        /// What the value must look like, or why it was rejected.
        reason: &'static str,
    },

    /// A table that a binary reads from `config.toml`, such as `[mcp]`, does
    /// not fit that binary's settings.
    #[error("invalid [{table}] table in the config file: {message}")]
    InvalidExtension {
        /// The table's name.
        table: &'static str,
        /// The parser's message, without quoted values.
        message: String,
    },

    /// A secret file named by a variable or key cannot be read.
    #[error("cannot read {name} {}", path.display())]
    SecretFile {
        /// The variable or key naming the file.
        name: &'static str,
        /// The file that could not be read.
        path: PathBuf,
        /// The read failure.
        source: std::io::Error,
    },
}

/// Why a JSON body could not be decoded, without any value from the body.
///
/// Keeps serde's error category, the line and column, and what was expected;
/// a quoted string, number, field or variant name from the body is dropped,
/// and a custom decoder message is replaced with a fixed one.
///
/// ```
/// use radarr_core::error::DeserializationError;
///
/// let source = serde_json::from_str::<u32>(r#""hunter2""#).unwrap_err();
/// let error = DeserializationError::from(source);
/// assert_eq!(
///     error.to_string(),
///     "invalid type: string, expected u32 at line 1 column 9"
/// );
/// assert!(!format!("{error:?}").contains("hunter2"));
/// ```
#[derive(Debug, Clone)]
pub struct DeserializationError {
    category: Category,
    message: String,
    line: usize,
    column: usize,
}

impl DeserializationError {
    /// Returns serde's classification of the failure.
    pub fn category(&self) -> Category {
        self.category
    }

    /// The failure without its position.
    pub(crate) fn message(&self) -> &str {
        &self.message
    }

    /// Returns the one-based line where decoding failed, or zero when unknown.
    pub fn line(&self) -> usize {
        self.line
    }

    /// Returns the column where decoding failed, or zero when unknown.
    pub fn column(&self) -> usize {
        self.column
    }
}

impl From<serde_json::Error> for DeserializationError {
    fn from(error: serde_json::Error) -> Self {
        let full = error.to_string();
        let position = format!(" at line {} column {}", error.line(), error.column());
        let message = full.strip_suffix(&position).unwrap_or(&full);
        let message = match error.classify() {
            Category::Io | Category::Syntax | Category::Eof => message.to_owned(),
            Category::Data => {
                redact_data_message(message).unwrap_or_else(|| UNMATCHED_DATA_MESSAGE.to_owned())
            }
        };
        Self {
            category: error.classify(),
            message,
            line: error.line(),
            column: error.column(),
        }
    }
}

impl fmt::Display for DeserializationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)?;
        if self.line > 0 {
            write!(f, " at line {} column {}", self.line, self.column)?;
        }
        Ok(())
    }
}

impl std::error::Error for DeserializationError {}

/// Rewrites serde's standard data-error texts without the values they quote,
/// returning `None` for any other text.
pub(crate) fn redact_data_message(message: &str) -> Option<String> {
    for prefix in ["invalid type: ", "invalid value: "] {
        if let Some(rest) = message.strip_prefix(prefix) {
            let (unexpected, expected) = rest.rsplit_once(", expected ")?;
            let kind = unexpected
                .split(['"', '`'])
                .next()
                .unwrap_or_default()
                .trim();
            return Some(format!("{prefix}{kind}, expected {expected}"));
        }
    }
    for (prefix, empty) in [
        ("unknown variant ", ", there are no variants"),
        ("unknown field ", ", there are no fields"),
    ] {
        if message.starts_with(prefix) {
            // With no candidates, any `, expected ` in the message is part of
            // the name taken from the body.
            if message.ends_with(empty) {
                return Some(format!("{prefix}{OMITTED}{empty}"));
            }
            let (_, expected) = message.rsplit_once(", expected ")?;
            return Some(format!("{prefix}{OMITTED}, expected {expected}"));
        }
    }
    ["missing field ", "duplicate field ", "invalid length "]
        .iter()
        .any(|prefix| message.starts_with(prefix))
        .then(|| message.to_owned())
}

/// Errors returned by `radarr-core`.
///
/// A variant's `Display` either includes its inner error or exposes it as
/// [`source()`](std::error::Error::source), never both, so a chain printer
/// such as anyhow's `{:#}` prints each cause once.
///
/// [`Error::public_message`] is the text to show a CLI user or an MCP client,
/// and [`Error::outcome_unknown`] says whether a failed mutating request may
/// still have been applied.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    /// Underlying HTTP transport failure (connect, TLS, a dropped connection).
    ///
    /// The request URL is removed. Built from a `reqwest::Error`, which routes
    /// timeouts to [`Error::Timeout`].
    #[error("HTTP transport error")]
    Http(#[source] reqwest::Error),

    /// A time limit ran out.
    #[error("{kind}")]
    Timeout {
        /// The limit that was hit.
        kind: TimeoutKind,
    },

    /// Radarr answered with a 3xx redirect, which is never followed.
    ///
    /// Not following it keeps the API key from being sent to another origin.
    /// The base URL usually points at a reverse proxy path or scheme that
    /// Radarr does not serve directly.
    #[error("{}", display_redirected(response.status(), location.as_deref()))]
    Redirected {
        /// Redirect target from the `Location` header, resolved against the
        /// request URL, with its userinfo, query string and fragment removed.
        location: Option<String>,
        /// The redirect itself. Its body can repeat the whole target.
        #[source]
        response: ApiError,
    },

    /// Radarr rejected the API key with HTTP 401.
    #[error(
        "authentication failed; check RADARR_API_KEY, RADARR_API_KEY_FILE, \
         --api-key, or api_key in config.toml"
    )]
    Authentication(#[source] ApiError),

    /// Radarr refused the request with HTTP 403.
    #[error("Radarr refused access to this resource (HTTP 403)")]
    Forbidden(#[source] ApiError),

    /// A typed by-id request found no resource.
    #[error("{kind} {id} not found.")]
    NotFound {
        /// Sentence-case resource noun.
        kind: &'static str,
        /// Requested resource id.
        id: String,
        /// Radarr's answer.
        #[source]
        response: ApiError,
    },

    /// The API returned a non-success status not covered by another variant.
    #[error("{0}")]
    Api(ApiError),

    /// The API returned HTTP 429.
    ///
    /// Honor `retry_after` before retrying.
    #[error("rate limited; retry after {}s", retry_after.as_secs())]
    RateLimited {
        /// Duration to wait before retrying.
        retry_after: Duration,
        /// Radarr's answer.
        #[source]
        response: ApiError,
    },

    /// A caller-provided argument was rejected before the request it guards was sent.
    ///
    /// Some methods read the current resource first, so a request may already
    /// have been made when this is returned.
    #[error("invalid input for {field}: {message}")]
    InvalidInput {
        /// The rejected argument or field.
        field: &'static str,
        /// What is wrong with it.
        message: String,
    },

    /// A response body did not have the expected shape.
    #[error("could not decode the response from {endpoint}")]
    Deserialization {
        /// The route of the typed method (`"/api/v3/tag"`), or
        /// `"raw request"` for [`RadarrClient::request`](crate::RadarrClient::request).
        /// A caller that reports a JSON conversion of its own with this variant
        /// names that conversion here.
        endpoint: &'static str,
        /// What failed and where, without values from the body.
        #[source]
        source: DeserializationError,
    },

    /// The request was not sent because the client's cancellation token was
    /// cancelled, which
    /// [`with_cancellation`](crate::RadarrClient::with_cancellation) sets.
    #[error("cancelled before the request was sent")]
    Cancelled,

    /// Configuration is invalid.
    #[error(transparent)]
    Config(#[from] ConfigError),

    /// Local I/O failure, such as a writer that rejects a download.
    #[error("I/O error")]
    Io(#[from] std::io::Error),

    /// No API key was provided by any source.
    #[error(
        "no API key configured; set RADARR_API_KEY, RADARR_API_KEY_FILE, \
         --api-key, or api_key in config.toml"
    )]
    MissingApiKey,

    /// A bulk delete sent in several requests failed after some of them succeeded.
    #[error(
        "bulk delete failed after deleting ids {:?}",
        deleted_ids.iter().map(|id| id.get()).collect::<Vec<_>>()
    )]
    PartialBulkDelete {
        /// Ids whose delete requests already succeeded, in send order.
        deleted_ids: Vec<MovieFileId>,
        /// The error from the request that failed.
        #[source]
        source: Box<Error>,
    },

    /// A provider create was refused because a field holds `********`.
    ///
    /// Radarr returns that placeholder in place of a stored secret, and would
    /// save it as the new provider's secret.
    #[error("{message}")]
    Refused {
        /// Explanation naming the fields.
        message: String,
        /// The fields, in the order named by the message.
        keys: Vec<String>,
    },

    /// Radarr answered, but without the one item that was asked for, such as
    /// the newest log file when it has none.
    ///
    /// The methods of this crate return an empty answer as it is; this is for
    /// callers that need one item from it.
    #[error("{message}")]
    Unmatched {
        /// What was asked for and is missing.
        message: String,
    },
}

const _: () = {
    const fn assert<T: Send + Sync + 'static>() {}
    assert::<Error>();
};

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        let error = error.without_url();
        if !error.is_timeout() {
            return Self::Http(error);
        }
        let kind = if error.is_connect() {
            TimeoutKind::Connect
        } else if error.is_body() || error.is_decode() {
            TimeoutKind::Transfer
        } else {
            TimeoutKind::Request
        };
        Self::Timeout { kind }
    }
}

impl Error {
    /// Returns true for [`Error::NotFound`] and for [`Error::Api`] carrying HTTP 404.
    ///
    /// Every other variant, [`Error::PartialBulkDelete`] included, returns
    /// false.
    pub fn is_not_found(&self) -> bool {
        matches!(self, Error::NotFound { .. })
            || matches!(self, Error::Api(api) if api.status() == 404)
    }

    /// Returns the unsuccessful response behind this error: its status and its
    /// body as Radarr sent it, with bytes that are not UTF-8 replaced.
    ///
    /// The body of an [`Error::Authentication`], [`Error::Forbidden`],
    /// [`Error::NotFound`], [`Error::RateLimited`] or [`Error::Redirected`]
    /// that could not be read to its end is what arrived of it.
    ///
    /// `None` when no such response arrived. An [`Error::PartialBulkDelete`]
    /// returns the one that stopped it.
    pub fn response(&self) -> Option<&ApiError> {
        match self {
            Self::Redirected { response, .. }
            | Self::Authentication(response)
            | Self::Forbidden(response)
            | Self::NotFound { response, .. }
            | Self::Api(response)
            | Self::RateLimited { response, .. } => Some(response),
            Self::PartialBulkDelete { source, .. } => source.response(),
            Self::Http(_)
            | Self::Timeout { .. }
            | Self::InvalidInput { .. }
            | Self::Deserialization { .. }
            | Self::Cancelled
            | Self::Config(_)
            | Self::Io(_)
            | Self::MissingApiKey
            | Self::Refused { .. }
            | Self::Unmatched { .. } => None,
        }
    }

    /// Returns true when a failed request may still have reached Radarr.
    ///
    /// That is a request or transfer timeout, or a transport failure after
    /// the connection was made: no usable answer came back. An
    /// [`Error::PartialBulkDelete`] returns what the error that stopped it
    /// does. Read a resource back before retrying a mutating request that
    /// failed this way.
    pub fn outcome_unknown(&self) -> bool {
        match self {
            Self::Timeout { kind } => matches!(kind, TimeoutKind::Request | TimeoutKind::Transfer),
            Self::Http(error) => !error.is_connect() && !error.is_builder(),
            Self::PartialBulkDelete { source, .. } => source.outcome_unknown(),
            Self::Redirected { .. }
            | Self::Authentication(_)
            | Self::Forbidden(_)
            | Self::NotFound { .. }
            | Self::Api(_)
            | Self::RateLimited { .. }
            | Self::InvalidInput { .. }
            | Self::Deserialization { .. }
            | Self::Cancelled
            | Self::Config(_)
            | Self::Io(_)
            | Self::MissingApiKey
            | Self::Refused { .. }
            | Self::Unmatched { .. } => false,
        }
    }

    /// Returns text safe to show a CLI user or an MCP client.
    ///
    /// It never holds the request URL or serde text, and it leaves out the
    /// error's [`source()`](std::error::Error::source). An [`Error::Api`] shows
    /// Radarr's own message, or the whole response body when that holds none; a
    /// validation body can echo submitted secrets. The response of any other
    /// error is left to [`response()`](Self::response). A transport failure names its
    /// cause when it is a known one, such as "connection refused", "connection
    /// closed early", "TLS handshake failed" or "DNS lookup failed".
    pub fn public_message(&self) -> Cow<'_, str> {
        match self {
            Self::Http(error) => match transport_cause(error) {
                Some(cause) => Cow::Owned(format!("HTTP transport error: {cause}")),
                None => Cow::Borrowed("HTTP transport error"),
            },
            Self::Redirected { response, .. } => {
                Cow::Owned(redirected_without_location(response.status()))
            }
            Self::Io(error) => Cow::Owned(format!("I/O error ({})", error.kind())),
            Self::Timeout { .. }
            | Self::Authentication(_)
            | Self::Forbidden(_)
            | Self::NotFound { .. }
            | Self::Api(_)
            | Self::RateLimited { .. }
            | Self::InvalidInput { .. }
            | Self::Deserialization { .. }
            | Self::Cancelled
            | Self::Config(_)
            | Self::MissingApiKey
            | Self::PartialBulkDelete { .. }
            | Self::Refused { .. }
            | Self::Unmatched { .. } => Cow::Owned(self.to_string()),
        }
    }
}

/// The name of the innermost known cause behind `error`.
fn transport_cause(error: &reqwest::Error) -> Option<&'static str> {
    if error.is_timeout() {
        return Some("timed out");
    }
    let mut named = None;
    let mut next = std::error::Error::source(error);
    while let Some(cause) = next {
        named = cause_name(cause).or(named);
        next = cause.source();
    }
    named
}

/// The name of one `cause`, from its text or, for an I/O error, its kind.
fn cause_name(cause: &(dyn std::error::Error + 'static)) -> Option<&'static str> {
    let text = cause.to_string().to_ascii_lowercase();
    if text.contains("dns error") || text.contains("failed to lookup address") {
        return Some("DNS lookup failed");
    }
    if text.contains("certificate") || text.contains("tls") || text.contains("handshake") {
        return Some("TLS handshake failed");
    }
    // The HTTP library reports an answer that never came without an I/O error.
    if text.contains("connection closed") {
        return Some("connection closed early");
    }
    let kind = cause.downcast_ref::<std::io::Error>()?.kind();
    IO_CAUSES
        .iter()
        .find_map(|(known, name)| (*known == kind).then_some(*name))
}

/// The [`Result`](std::result::Result) of every fallible operation, with the
/// crate's [`Error`](enum@Error).
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;

    use reqwest::StatusCode;

    use super::{ApiError, ConfigError, DeserializationError, Error, TimeoutKind, cause_name};
    use crate::client::error_body::body_error;
    use crate::models::MovieFileId;

    fn ids(raw: &[i32]) -> Vec<MovieFileId> {
        raw.iter().map(|&id| id.try_into().unwrap()).collect()
    }

    /// The [`Error::Api`] the transport builds for `status` and `body`.
    fn api_error(status: u16, body: &str) -> Error {
        let status = StatusCode::from_u16(status).expect("a valid status code");
        body_error(status, body.as_bytes())
    }

    #[test]
    fn api_error_extracts_json_message() {
        let err = api_error(404, r#"{"message":"not found"}"#);
        assert_eq!(err.to_string(), "API error (404): not found");
    }

    #[test]
    fn api_error_falls_back_to_raw_body() {
        let err = api_error(500, "boom");
        assert_eq!(err.to_string(), "API error (500): boom");
    }

    #[test]
    fn api_error_shows_the_message_and_keeps_the_body_beside_it() {
        let body = r#"{"message":"The Secret: Dare to Dream","password":"hunter2"}"#;
        let err = api_error(400, body);
        assert_eq!(
            err.to_string(),
            "API error (400): The Secret: Dare to Dream"
        );
        let Error::Api(api) = &err else {
            panic!("expected Error::Api, got {err:?}");
        };
        assert_eq!(api.message(), body);
    }

    #[test]
    fn api_error_uses_title_for_404() {
        let err = api_error(404, r#"{"title":"Not Found","status":404}"#);
        assert_eq!(err.to_string(), "API error (404): Not Found");
    }

    #[test]
    fn api_error_message_wins_over_title_for_404() {
        let err = api_error(404, r#"{"message":"gone","title":"Not Found"}"#);
        assert_eq!(err.to_string(), "API error (404): gone");
    }

    #[test]
    fn api_error_400_preserves_validation_body() {
        let body = r#"{"title":"One or more validation errors occurred.","errors":{"name":["x"]}}"#;
        let err = api_error(400, body);
        assert_eq!(err.to_string(), format!("API error (400): {body}"));
    }

    #[test]
    fn api_error_shows_the_whole_body_when_its_message_is_blank() {
        for body in [r#"{"message":"","code":7}"#, r#"{"message":" "}"#] {
            let err = api_error(500, body);
            assert_eq!(err.to_string(), format!("API error (500): {body}"));
        }
        let err = api_error(500, r#"{"message":"","detail":"disk full"}"#);
        assert_eq!(err.to_string(), "API error (500): disk full");
    }

    #[test]
    fn api_error_empty_body_has_no_trailing_colon() {
        let err = api_error(500, "   ");
        assert_eq!(err.to_string(), "API error (500)");
    }

    /// Asserts `err` keeps its cause as `source` and leaves it out of its own
    /// `Display`, so a `{err:#}` chain prints the cause once.
    fn assert_cause_only_in_source(err: &Error) {
        let source = std::error::Error::source(err).expect("the cause is kept as source");
        let display = err.to_string();
        let cause = source.to_string();
        assert!(
            !display.contains(&cause),
            "Display {display:?} repeats its source {cause:?}"
        );
    }

    #[tokio::test]
    async fn http_error_leaves_its_cause_to_source() {
        let err = Error::from(connection_refused().await);
        assert_eq!(err.to_string(), "HTTP transport error");
        assert_cause_only_in_source(&err);
    }

    #[test]
    fn deserialization_error_leaves_its_cause_to_source() {
        let cause = serde_json::from_slice::<serde_json::Value>(b"{\"id\": }")
            .expect_err("the body is not JSON");
        let err = Error::Deserialization {
            endpoint: "/api/v3/tag",
            source: cause.into(),
        };
        assert_eq!(
            err.to_string(),
            "could not decode the response from /api/v3/tag"
        );
        assert_cause_only_in_source(&err);
    }

    #[test]
    fn secret_file_config_error_leaves_the_os_error_to_source() {
        let err = Error::Config(ConfigError::SecretFile {
            name: "RADARR_API_KEY_FILE",
            path: "/run/secrets/radarr".into(),
            source: std::io::Error::other("disk on fire"),
        });
        assert_eq!(
            err.to_string(),
            "cannot read RADARR_API_KEY_FILE /run/secrets/radarr"
        );
        assert_cause_only_in_source(&err);
    }

    #[test]
    fn deserialization_error_keeps_the_expected_type_but_not_the_value() {
        let cause = serde_json::from_str::<u32>(r#""secret-value""#).expect_err("not a u32");
        let err = DeserializationError::from(cause);
        assert_eq!(
            err.to_string(),
            "invalid type: string, expected u32 at line 1 column 14"
        );
        assert_eq!(err.category(), serde_json::error::Category::Data);
        assert_eq!((err.line(), err.column()), (1, 14));
    }

    #[test]
    fn deserialization_error_masks_an_unknown_variant_name() {
        #[derive(Debug, serde::Deserialize)]
        enum Kind {
            Alpha,
        }
        let cause = serde_json::from_str::<Kind>(r#""secret-value""#).expect_err("no such variant");
        assert_eq!(
            DeserializationError::from(cause).to_string(),
            "unknown variant ********, expected `Alpha` at line 1 column 14"
        );
    }

    #[test]
    fn deserialization_error_replaces_a_custom_message() {
        let cause = <serde_json::Error as serde::de::Error>::custom("secret-value");
        assert_eq!(
            DeserializationError::from(cause).to_string(),
            "response contained data that does not match the expected type"
        );
    }

    /// A transport error from a request to a port nothing listens on.
    async fn connection_refused() -> reqwest::Error {
        // A privileged port, which no test server can be given.
        reqwest::Client::new()
            .get("http://127.0.0.1:9/api/v3/system/status?apikey=k")
            .send()
            .await
            .expect_err("nothing listens on the closed port")
    }

    #[tokio::test]
    async fn public_message_names_a_refused_connection_without_the_url() {
        let err = Error::from(connection_refused().await);
        let message = err.public_message();
        assert!(message.contains("connection refused"), "{message}");
        assert!(!message.contains("http://"), "{message}");
        assert!(!format!("{err:?}").contains("http://"), "{err:?}");
    }

    #[test]
    fn an_io_cause_is_named_by_its_kind_unless_its_text_says_more() {
        let name = |error: std::io::Error| cause_name(&error);
        assert_eq!(
            name(ErrorKind::HostUnreachable.into()),
            Some("host unreachable")
        );
        assert_eq!(
            name(ErrorKind::NetworkUnreachable.into()),
            Some("network unreachable")
        );
        assert_eq!(
            name(std::io::Error::new(
                ErrorKind::UnexpectedEof,
                "tls handshake eof"
            )),
            Some("TLS handshake failed")
        );
        assert_eq!(name(ErrorKind::Other.into()), None);
    }

    #[tokio::test]
    async fn a_refused_connection_has_a_known_outcome() {
        assert!(!Error::from(connection_refused().await).outcome_unknown());
    }

    #[test]
    fn outcome_is_unknown_only_after_the_request_may_have_reached_radarr() {
        let timeout = |kind| Error::Timeout { kind };
        assert!(timeout(TimeoutKind::Request).outcome_unknown());
        assert!(timeout(TimeoutKind::Transfer).outcome_unknown());
        assert!(!timeout(TimeoutKind::Connect).outcome_unknown());
        assert!(!Error::Authentication(ApiError::new(401, "")).outcome_unknown());
        assert!(!Error::Cancelled.outcome_unknown());
        assert!(!api_error(500, "boom").outcome_unknown());
    }

    #[test]
    fn a_partial_bulk_delete_is_as_unknown_as_the_request_that_failed() {
        let partial = |source| Error::PartialBulkDelete {
            deleted_ids: ids(&[1]),
            source: Box::new(source),
        };
        let kind = TimeoutKind::Request;
        assert!(partial(Error::Timeout { kind }).outcome_unknown());
        assert!(!partial(api_error(500, "boom")).outcome_unknown());
    }

    #[test]
    fn public_message_drops_the_redirect_location_and_serde_text() {
        let redirected = Error::Redirected {
            location: Some("https://proxy.example/radarr/".into()),
            response: ApiError::new(301, "Moved to https://proxy.example/radarr/?apikey=x"),
        };
        assert_eq!(
            redirected.public_message(),
            "Radarr redirected the request (HTTP 301); set base_url to the final URL"
        );
        let cause = serde_json::from_str::<u32>(r#""secret-value""#).expect_err("not a u32");
        let decode = Error::Deserialization {
            endpoint: "/api/v3/tag",
            source: cause.into(),
        };
        assert_eq!(
            decode.public_message(),
            "could not decode the response from /api/v3/tag"
        );
    }

    #[test]
    fn an_answer_without_the_item_asked_for_shows_its_message_and_has_a_known_outcome() {
        let err = Error::Unmatched {
            message: "Radarr has no log files to read".into(),
        };
        assert_eq!(err.public_message(), "Radarr has no log files to read");
        assert!(!err.outcome_unknown());
        assert!(!err.is_not_found());
    }

    #[test]
    fn public_message_keeps_radarrs_own_message() {
        let err = api_error(500, r#"{"message":"bad key: abc123"}"#);
        assert_eq!(err.public_message(), "API error (500): bad key: abc123");
    }

    #[test]
    fn public_message_names_the_timeout() {
        let err = Error::Timeout {
            kind: TimeoutKind::Request,
        };
        assert_eq!(
            err.public_message(),
            "timed out waiting for Radarr to answer"
        );
    }

    #[test]
    fn io_error_leaves_its_cause_to_source() {
        let cause = std::fs::read_to_string("/nonexistent/radarr-core-error-test")
            .expect_err("the file does not exist");
        let err = Error::from(cause);
        assert_eq!(err.to_string(), "I/O error");
        assert_cause_only_in_source(&err);
    }

    #[test]
    fn partial_bulk_delete_names_the_deleted_ids_and_leaves_the_cause_to_source() {
        let err = Error::PartialBulkDelete {
            deleted_ids: ids(&[1, 2]),
            source: Box::new(api_error(500, "boom")),
        };
        assert_eq!(
            err.to_string(),
            "bulk delete failed after deleting ids [1, 2]"
        );
        let source = std::error::Error::source(&err).map(ToString::to_string);
        assert_eq!(source.as_deref(), Some("API error (500): boom"));
        assert_cause_only_in_source(&err);
    }

    #[test]
    fn partial_bulk_delete_is_not_a_not_found_even_when_the_cause_is() {
        let err = Error::PartialBulkDelete {
            deleted_ids: ids(&[1]),
            source: Box::new(api_error(404, "")),
        };
        assert!(!err.is_not_found());
    }

    #[test]
    fn is_not_found_only_for_404() {
        assert!(api_error(404, "").is_not_found());
        assert!(!api_error(500, "").is_not_found());
    }
}
