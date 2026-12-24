//! Turns an unsuccessful response into an [`Error`], keeping its body as Radarr
//! sent it.

use reqwest::StatusCode;

use super::reply::Reply;
use crate::error::{ApiError, Error};

/// The error for an unsuccessful `reply`: [`Error::Authentication`] for a
/// 401, [`Error::Forbidden`] for a 403, and otherwise an [`Error::Api`] with
/// the whole body; a failure reading it is [`Error::Http`] or
/// [`Error::Timeout`].
pub(crate) async fn reply_error(reply: Reply) -> Error {
    let status = reply.status();
    if let Some(error) = access_error(status) {
        return error;
    }
    match reply.bytes().await {
        Ok(body) => api_error(status, &body),
        Err(error) => Error::from(error),
    }
}

/// The error for `status` and its `body`, mapped as [`reply_error`] maps it.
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

/// The [`Error::Api`] carrying `body`.
fn api_error(status: StatusCode, body: &[u8]) -> Error {
    let body = String::from_utf8_lossy(body).into_owned();
    Error::Api(ApiError::new(status.as_u16(), body))
}
