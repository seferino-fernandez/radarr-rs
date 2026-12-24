//! [`Reply`], the response a transport backend hands back: a status, the
//! headers and a body that is either still streaming or already in memory.

use bytes::Bytes;
use reqwest::header::HeaderMap;
use reqwest::{Response, StatusCode};
use url::Url;

use super::transport::transport_error;
use crate::Result;
use crate::error::TimeoutKind;

/// One response, read the same way whichever backend produced it.
pub(crate) struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    url: Url,
    body: ReplyBody,
}

enum ReplyBody {
    /// A body still arriving, under the request's timeout of this kind.
    Streaming(Response, TimeoutKind),
    #[cfg(any(test, feature = "test-util"))]
    Buffered(Option<Bytes>),
}

impl Reply {
    /// The `response` to a request limited by the `timeout` kind, which a
    /// body that stalls is reported as.
    pub(crate) fn streaming(response: Response, timeout: TimeoutKind) -> Self {
        Self {
            status: response.status(),
            headers: response.headers().clone(),
            url: response.url().clone(),
            body: ReplyBody::Streaming(response, timeout),
        }
    }

    /// A response whose whole body is already in memory, answered for `url`.
    #[cfg(any(test, feature = "test-util"))]
    pub(crate) const fn buffered(
        status: StatusCode,
        headers: HeaderMap,
        url: Url,
        body: Bytes,
    ) -> Self {
        Self {
            status,
            headers,
            url,
            body: ReplyBody::Buffered(Some(body)),
        }
    }

    pub(crate) const fn status(&self) -> StatusCode {
        self.status
    }

    pub(crate) const fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// The URL the response answered, which a relative `Location` resolves
    /// against.
    pub(crate) const fn url(&self) -> &Url {
        &self.url
    }

    /// The next chunk of the body, or `None` once it is exhausted.
    pub(crate) async fn chunk(&mut self) -> Result<Option<Bytes>> {
        match &mut self.body {
            ReplyBody::Streaming(response, timeout) => response
                .chunk()
                .await
                .map_err(|error| transport_error(*timeout, error)),
            #[cfg(any(test, feature = "test-util"))]
            ReplyBody::Buffered(body) => Ok(body.take().filter(|bytes| !bytes.is_empty())),
        }
    }

    /// The rest of the body.
    pub(crate) async fn bytes(self) -> Result<Bytes> {
        match self.body {
            ReplyBody::Streaming(response, timeout) => response
                .bytes()
                .await
                .map_err(|error| transport_error(timeout, error)),
            #[cfg(any(test, feature = "test-util"))]
            ReplyBody::Buffered(body) => Ok(body.unwrap_or_default()),
        }
    }
}
