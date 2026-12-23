//! Turns an unsuccessful response body into an [`ApiError`]: read at most
//! [`MAX_ERROR_BODY_BYTES`] of it and mask every secret it echoes.

use std::fmt;

use reqwest::StatusCode;
use serde_json::Value;

use super::reply::Reply;
use crate::error::{ApiError, Error};
use crate::redact::{self, Secrets};
use secrecy::SecretString;

/// The most bytes of an error body kept for an [`ApiError`].
pub(crate) const MAX_ERROR_BODY_BYTES: usize = 8_192;

/// The message of an [`ApiError`] whose body is longer than
/// [`MAX_ERROR_BODY_BYTES`].
const OVERSIZED_MESSAGE: &str = "upstream error response exceeded the 8192-byte limit";

/// Reads up to one byte past [`MAX_ERROR_BODY_BYTES`] of `reply`'s body,
/// enough to tell an oversized body apart without buffering it.
pub(crate) async fn read_capped(mut reply: Reply) -> reqwest::Result<Vec<u8>> {
    let limit = MAX_ERROR_BODY_BYTES.saturating_add(1);
    let mut body = Vec::with_capacity(limit);
    while body.len() < limit {
        let Some(chunk) = reply.chunk().await? else {
            break;
        };
        let take = limit.saturating_sub(body.len()).min(chunk.len());
        body.extend_from_slice(chunk.get(..take).unwrap_or_default());
    }
    Ok(body)
}

/// Masks the secrets an error body may echo with the [`redact::text`] rules
/// and the configured API key.
#[derive(Clone)]
pub(crate) struct ErrorBodyRedactor {
    secrets: Secrets,
}

impl fmt::Debug for ErrorBodyRedactor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ErrorBodyRedactor").finish_non_exhaustive()
    }
}

impl ErrorBodyRedactor {
    /// A redactor that also masks every occurrence of `api_key`.
    pub(crate) fn new(api_key: SecretString) -> Self {
        Self {
            secrets: Secrets::new(api_key),
        }
    }

    /// The [`Error::Api`] for `status` and a `body` read by [`read_capped`] or
    /// in full.
    ///
    /// An oversized body is never cut into the message, since the cut could
    /// fall inside a secret and leave its prefix unmasked.
    pub(crate) fn api_error(&self, status: StatusCode, body: &[u8]) -> Error {
        let message = match body.get(..MAX_ERROR_BODY_BYTES) {
            Some(prefix) if body.len() > MAX_ERROR_BODY_BYTES => self.oversized_message(prefix),
            _ => self.redact(&String::from_utf8_lossy(body)),
        };
        Error::Api(ApiError::new(status.as_u16(), message))
    }

    /// The over-limit notice, with the upstream message when the capped
    /// `prefix` still parses as JSON and the result stays within the cap.
    fn oversized_message(&self, prefix: &[u8]) -> String {
        let extracted = serde_json::from_slice::<Value>(prefix)
            .ok()
            .and_then(|parsed| {
                ["message", "detail", "title"]
                    .iter()
                    .find_map(|key| parsed.get(*key).and_then(Value::as_str).map(str::to_owned))
            })
            .map(|message| format!("{OVERSIZED_MESSAGE}: {}", self.redact(&message)));
        extracted
            .filter(|message| message.len() <= MAX_ERROR_BODY_BYTES)
            .unwrap_or_else(|| OVERSIZED_MESSAGE.to_owned())
    }

    /// Masks `text`, keeping it byte for byte where nothing is masked so a
    /// JSON body keeps its layout.
    fn redact(&self, text: &str) -> String {
        redact::text(text, &self.secrets).into_owned()
    }
}
