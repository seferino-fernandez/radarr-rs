//! Turns an unsuccessful response into an [`Error`], keeping at most
//! [`MAX_ERROR_BODY_BYTES`] of its body as Radarr sent it.

use reqwest::StatusCode;
use serde_json::Value;

use super::reply::Reply;
use crate::error::{ApiError, Error};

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

/// The error for an unsuccessful `reply`: [`Error::Authentication`] for a
/// 401, [`Error::Forbidden`] for a 403, and otherwise an [`Error::Api`] with
/// the body read only up to [`MAX_ERROR_BODY_BYTES`]; a failure reading it is
/// [`Error::Http`] or [`Error::Timeout`].
pub(crate) async fn reply_error(reply: Reply) -> Error {
    let status = reply.status();
    if let Some(error) = access_error(status) {
        return error;
    }
    match read_capped(reply).await {
        Ok(body) => api_error(status, &body),
        Err(error) => Error::from(error),
    }
}

/// The error for `status` and a `body` read by [`read_capped`] or in full,
/// mapped as [`reply_error`] maps it.
pub(crate) fn body_error(status: StatusCode, body: &[u8]) -> Error {
    access_error(status).unwrap_or_else(|| api_error(status, body))
}

/// [`Error::Authentication`] for a 401 and [`Error::Forbidden`] for a 403.
fn access_error(status: StatusCode) -> Option<Error> {
    match status {
        StatusCode::UNAUTHORIZED => Some(Error::Authentication),
        StatusCode::FORBIDDEN => Some(Error::Forbidden),
        _ => None,
    }
}

/// The [`Error::Api`] carrying `body`, or [`oversized_message`] when it is
/// longer than [`MAX_ERROR_BODY_BYTES`].
fn api_error(status: StatusCode, body: &[u8]) -> Error {
    let message = match body.get(..MAX_ERROR_BODY_BYTES) {
        Some(prefix) if body.len() > MAX_ERROR_BODY_BYTES => oversized_message(prefix),
        _ => String::from_utf8_lossy(body).into_owned(),
    };
    Error::Api(ApiError::new(status.as_u16(), message))
}

/// The over-limit notice, with the upstream message when the capped
/// `prefix` still parses as JSON and the result stays within the cap.
fn oversized_message(prefix: &[u8]) -> String {
    let extracted = serde_json::from_slice::<Value>(prefix)
        .ok()
        .and_then(|parsed| {
            ["message", "detail", "title"]
                .iter()
                .find_map(|key| parsed.get(*key).and_then(Value::as_str).map(str::to_owned))
        })
        .map(|message| format!("{OVERSIZED_MESSAGE}: {message}"));
    extracted
        .filter(|message| message.len() <= MAX_ERROR_BODY_BYTES)
        .unwrap_or_else(|| OVERSIZED_MESSAGE.to_owned())
}
