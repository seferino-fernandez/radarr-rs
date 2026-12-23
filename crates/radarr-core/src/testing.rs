//! An in-memory transport for tests that need canned Radarr responses
//! without a server.
//!
//! Available with the `test-util` feature and not covered by semver. Build a
//! client on an [`InMemory`] with
//! [`RadarrClientBuilder::transport`](crate::RadarrClientBuilder::transport),
//! queue responses with [`InMemory::respond`], and read what the client sent
//! with [`InMemory::requests`].
//!
//! ```
//! use radarr_core::testing::{Canned, InMemory};
//! use radarr_core::{Method, RadarrClient, SecretString};
//!
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() -> radarr_core::Result<()> {
//! let server = InMemory::new();
//! server.respond(Method::GET, "/api/v3/tag", Canned::json(&serde_json::json!([])));
//! let client = RadarrClient::builder()
//!     .api_key(SecretString::from("test-key"))
//!     .transport(server.clone())
//!     .build()?;
//! assert!(client.tags().list().await?.is_empty());
//! assert_eq!(server.requests()[0].path(), "/api/v3/tag");
//! # Ok(())
//! # }
//! ```

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bytes::Bytes;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Method, StatusCode};
use serde::Serialize;

pub use crate::client::request_spec::RequestSpec;

/// Answers requests with canned responses keyed by method and route
/// template, and records every request it receives.
///
/// Clones share the same responses and the same request history. A request
/// is answered by the responses queued for its method and route template
/// (such as `/api/v3/movie/{id}`), or failing that for its method and path
/// (such as `/api/v3/movie/42`, the only key a raw request can match).
/// Queued responses are served in order and the last one repeats. A request
/// with no response queued is answered with the [`fallback`](Self::fallback)
/// response, or else with a 404 naming its route.
#[derive(Clone, Debug, Default)]
pub struct InMemory {
    state: Arc<Mutex<State>>,
}

#[derive(Debug, Default)]
struct State {
    responses: HashMap<(Method, String), VecDeque<Canned>>,
    fallback: Option<Canned>,
    requests: Vec<RequestSpec>,
}

impl InMemory {
    /// Creates a transport with no responses and no recorded requests.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues `response` for requests with `method` and `route`.
    ///
    /// `route` is a route template or a path. Returns `self` so responses can
    /// be chained.
    pub fn respond(&self, method: Method, route: &str, response: Canned) -> &Self {
        self.state()
            .responses
            .entry((method, route.to_owned()))
            .or_default()
            .push_back(response);
        self
    }

    /// Answers every request that has no response queued with `response`.
    ///
    /// Returns `self` so responses can be chained.
    pub fn fallback(&self, response: Canned) -> &Self {
        self.state().fallback = Some(response);
        self
    }

    /// Returns every request received so far, in arrival order.
    #[must_use]
    pub fn requests(&self) -> Vec<RequestSpec> {
        self.state().requests.clone()
    }

    /// Records `spec` and returns the response for it.
    pub(crate) fn answer(&self, spec: RequestSpec) -> Canned {
        let mut state = self.state();
        let keys = [
            (spec.method().clone(), spec.route().to_owned()),
            (spec.method().clone(), spec.path()),
        ];
        let response = keys
            .iter()
            .find_map(|key| {
                let queue = state.responses.get_mut(key)?;
                if queue.len() > 1 {
                    queue.pop_front()
                } else {
                    queue.front().cloned()
                }
            })
            .or_else(|| state.fallback.clone())
            .unwrap_or_else(|| {
                Canned::status(404).text(format!(
                    "no canned response for {} {}",
                    spec.method(),
                    spec.route()
                ))
            });
        state.requests.push(spec);
        response
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One canned response: a status, headers and a body.
#[derive(Clone, Debug)]
pub struct Canned {
    status: StatusCode,
    headers: HeaderMap,
    body: Bytes,
}

impl Canned {
    /// Creates a response with `status` and an empty body.
    ///
    /// A status outside `100..=999` becomes 500.
    #[must_use]
    pub fn status(status: u16) -> Self {
        Self {
            status: StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            headers: HeaderMap::new(),
            body: Bytes::new(),
        }
    }

    /// Creates a 200 response with an empty body.
    #[must_use]
    pub fn ok() -> Self {
        Self::status(200)
    }

    /// Creates a 200 response whose body is `value` as JSON.
    ///
    /// # Panics
    ///
    /// Panics when `value` cannot be serialized as JSON.
    #[must_use]
    pub fn json<T: Serialize + ?Sized>(value: &T) -> Self {
        Self::ok().with_json(value)
    }

    /// Replaces the body with `value` as JSON and sets `Content-Type: application/json`.
    ///
    /// # Panics
    ///
    /// Panics when `value` cannot be serialized as JSON.
    #[must_use]
    pub fn with_json<T: Serialize + ?Sized>(self, value: &T) -> Self {
        #[expect(
            clippy::expect_used,
            reason = "a canned body that cannot be serialized is a broken test"
        )]
        let body = serde_json::to_vec(value).expect("a canned JSON body serializes");
        self.header("content-type", "application/json").body(body)
    }

    /// Replaces the body with `text`.
    #[must_use]
    pub fn text(self, text: impl Into<String>) -> Self {
        self.body(text.into())
    }

    /// Replaces the body with `bytes`.
    #[must_use]
    pub fn body(mut self, bytes: impl Into<Bytes>) -> Self {
        self.body = bytes.into();
        self
    }

    /// Adds the header `name: value`.
    ///
    /// # Panics
    ///
    /// Panics when `name` or `value` is not a valid header.
    #[must_use]
    pub fn header(mut self, name: &str, value: &str) -> Self {
        #[expect(
            clippy::expect_used,
            reason = "a canned header that is not valid is a broken test"
        )]
        let (name, value) = (
            HeaderName::try_from(name).expect("a valid header name"),
            HeaderValue::try_from(value).expect("a valid header value"),
        );
        self.headers.append(name, value);
        self
    }

    pub(crate) fn into_parts(self) -> (StatusCode, HeaderMap, Bytes) {
        (self.status, self.headers, self.body)
    }
}

#[cfg(test)]
mod tests {
    use super::{Canned, InMemory};
    use crate::{Error, Method, RadarrClient, SecretString, models};

    fn client(server: &InMemory) -> RadarrClient {
        RadarrClient::builder()
            .api_key(SecretString::from("in-memory-key"))
            .transport(server.clone())
            .build()
            .expect("the key builds a client")
    }

    #[tokio::test]
    async fn responses_are_served_in_order_and_the_last_repeats() {
        let server = InMemory::new();
        server
            .respond(Method::GET, "/api/v3/tag", Canned::status(503))
            .respond(Method::GET, "/api/v3/tag", Canned::json(&[] as &[u8]));
        let client = client(&server);
        let first = client.tags().list().await.expect_err("the 503 comes first");
        assert!(
            matches!(&first, Error::Api(api) if api.status() == 503),
            "{first:?}"
        );
        for _ in 0..2 {
            assert_eq!(client.tags().list().await.expect("then the list"), []);
        }
        assert_eq!(server.requests().len(), 3);
    }

    #[tokio::test]
    async fn a_request_without_a_response_is_recorded_and_answered_with_404() {
        let server = InMemory::new();
        let id = models::TagId::try_from(4).expect("a positive id");
        let err = client(&server)
            .tags()
            .get(id)
            .await
            .expect_err("nothing is queued");
        assert!(
            matches!(err, Error::NotFound { kind: "Tag", .. }),
            "{err:?}"
        );
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].route(), "/api/v3/tag/{id}");
        assert_eq!(requests[0].path(), "/api/v3/tag/4");
    }

    #[tokio::test]
    async fn a_raw_request_matches_a_response_queued_for_its_path() {
        let server = InMemory::new();
        server.respond(
            Method::GET,
            "/api/v3/thing/a%2Fb",
            Canned::json(&serde_json::json!({"ok": true})),
        );
        let body: serde_json::Value = client(&server)
            .request(Method::GET, ["api", "v3", "thing", "a/b"])
            .send()
            .await
            .expect("the path matches");
        assert_eq!(body, serde_json::json!({"ok": true}));
    }

    #[tokio::test]
    async fn the_fallback_answers_requests_without_a_queued_response() {
        let server = InMemory::new();
        server
            .respond(Method::GET, "/api/v3/tag", Canned::json(&[] as &[u8]))
            .fallback(Canned::status(500).text("boom"));
        let client = client(&server);
        assert_eq!(client.tags().list().await.expect("the queued list"), []);
        let status = client.system().ping_status().await.expect("a status");
        assert_eq!(status, 500);
    }

    #[tokio::test]
    async fn clones_share_responses_and_history() {
        let server = InMemory::new();
        let clone = server.clone();
        clone.respond(Method::GET, "/ping", Canned::ok());
        client(&server)
            .system()
            .ping_status()
            .await
            .expect("the clone's response answers");
        assert_eq!(clone.requests(), server.requests());
    }

    #[tokio::test]
    async fn a_canned_header_reaches_the_status_mapping() {
        let server = InMemory::new();
        server.respond(
            Method::GET,
            "/api/v3/tag",
            Canned::status(429).header("Retry-After", "17"),
        );
        let err = client(&server).tags().list().await.expect_err("a 429");
        assert!(
            matches!(err, Error::RateLimited { retry_after } if retry_after.as_secs() == 17),
            "{err:?}"
        );
    }
}
