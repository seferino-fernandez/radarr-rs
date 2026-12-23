//! [`Reply`], the response a transport backend hands back: a status, the
//! headers and a body that is either still streaming or already in memory.

use bytes::Bytes;
use reqwest::header::HeaderMap;
use reqwest::{Response, StatusCode};
use url::Url;

/// One response, read the same way whichever backend produced it.
pub(crate) struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    url: Url,
    body: ReplyBody,
}

enum ReplyBody {
    Streaming(Response),
    #[cfg(any(test, feature = "test-util"))]
    Buffered(Option<Bytes>),
}

impl From<Response> for Reply {
    fn from(response: Response) -> Self {
        Self {
            status: response.status(),
            headers: response.headers().clone(),
            url: response.url().clone(),
            body: ReplyBody::Streaming(response),
        }
    }
}

impl Reply {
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
    pub(crate) async fn chunk(&mut self) -> reqwest::Result<Option<Bytes>> {
        match &mut self.body {
            ReplyBody::Streaming(response) => response.chunk().await,
            #[cfg(any(test, feature = "test-util"))]
            ReplyBody::Buffered(body) => Ok(body.take().filter(|bytes| !bytes.is_empty())),
        }
    }

    /// The rest of the body.
    pub(crate) async fn bytes(self) -> reqwest::Result<Bytes> {
        match self.body {
            ReplyBody::Streaming(response) => response.bytes().await,
            #[cfg(any(test, feature = "test-util"))]
            ReplyBody::Buffered(body) => Ok(body.unwrap_or_default()),
        }
    }
}
