//! Turns an unsuccessful response into an [`Error`], keeping its body as Radarr
//! sent it.

use reqwest::StatusCode;

use super::reply::Reply;
use crate::error::{ApiError, Error};

/// The error for an unsuccessful `reply`: [`Error::Authentication`] for a
/// 401, [`Error::Forbidden`] for a 403, and otherwise an [`Error::Api`], each
/// with the whole body.
///
/// A failure reading the body is [`Error::Http`] or [`Error::Timeout`],
/// except on a 401 or 403, which are what they are without all of it.
pub(crate) async fn reply_error(reply: Reply) -> Error {
    let status = reply.status();
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return response_error(answer(reply).await);
    }
    match reply.bytes().await {
        Ok(body) => body_error(status, &body),
        Err(error) => error,
    }
}

/// The error for `status` and its `body`, mapped as [`reply_error`] maps it.
pub(crate) fn body_error(status: StatusCode, body: &[u8]) -> Error {
    response_error(response(status, body))
}

/// `reply` as the [`ApiError`] of an error that says enough without its
/// body: of a body that breaks off, or stalls until the request times out, it
/// keeps what arrived.
pub(super) async fn answer(mut reply: Reply) -> ApiError {
    let mut body = Vec::new();
    while let Ok(Some(chunk)) = reply.chunk().await {
        body.extend_from_slice(&chunk);
    }
    response(reply.status(), &body)
}

fn response(status: StatusCode, body: &[u8]) -> ApiError {
    ApiError::new(status.as_u16(), String::from_utf8_lossy(body))
}

fn response_error(response: ApiError) -> Error {
    match response.status() {
        401 => Error::Authentication(response),
        403 => Error::Forbidden(response),
        _ => Error::Api(response),
    }
}
