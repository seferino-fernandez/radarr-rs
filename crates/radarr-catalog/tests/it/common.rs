//! An in-memory Radarr and the requests it received.

use radarr_core::testing::{Canned, InMemory, RequestSpec};
use radarr_core::{Method, RadarrClient, SecretString};
use serde_json::Value;

/// One request as the operation sent it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Sent {
    method: String,
    path: String,
    query: Vec<(String, String)>,
}

impl From<&RequestSpec> for Sent {
    fn from(request: &RequestSpec) -> Self {
        Self {
            method: request.method().to_string(),
            path: request.path(),
            query: request.query().to_vec(),
        }
    }
}

/// The request `method path?query`, with the query pairs in sent order.
pub(crate) fn sent(method: &str, path: &str, query: &[(&str, &str)]) -> Sent {
    Sent {
        method: method.to_owned(),
        path: path.to_owned(),
        query: query
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
    }
}

/// An empty in-memory Radarr and a client on it.
#[expect(
    clippy::expect_used,
    reason = "a fixed test key always builds a client"
)]
pub(crate) fn start() -> (InMemory, RadarrClient) {
    let server = InMemory::new();
    let client = RadarrClient::builder()
        .api_key(SecretString::from("catalogue-test-key"))
        .transport(server.clone())
        .build()
        .expect("the test key builds a client");
    (server, client)
}

/// Runs the tool of operation `O` with the JSON `arguments` and returns its
/// result.
#[cfg(feature = "mcp")]
#[expect(clippy::unwrap_used, reason = "a failed call fails the test")]
pub(crate) async fn call_tool<O: radarr_catalog::mcp::McpOperation>(
    client: &RadarrClient,
    arguments: Value,
) -> Value {
    let (params, shape) = O::params(serde_json::from_value(arguments).unwrap()).unwrap();
    O::handle_tool(client, params, shape).await.unwrap()
}

/// The HTTP method named `verb`.
#[expect(clippy::expect_used, reason = "a test names its methods with literals")]
pub(crate) fn method(verb: &str) -> Method {
    Method::from_bytes(verb.as_bytes()).expect("a valid HTTP method")
}

/// Answers `verb route` with `status` and a JSON `body`. `route` is a
/// route template or an encoded path.
#[track_caller]
pub(crate) fn reply(server: &InMemory, verb: &str, route: &str, status: u16, body: &Value) {
    server.respond(method(verb), route, Canned::status(status).with_json(body));
}

/// Answers `verb route` with `200` and a JSON `body`.
#[track_caller]
pub(crate) fn ok(server: &InMemory, verb: &str, route: &str, body: &Value) {
    reply(server, verb, route, 200, body);
}

/// Answers `verb route` with an empty `200`.
pub(crate) fn empty(server: &InMemory, verb: &str, route: &str) {
    server.respond(method(verb), route, Canned::ok());
}

/// Every request the server received, in order.
pub(crate) fn received(server: &InMemory) -> Vec<Sent> {
    server.requests().iter().map(Sent::from).collect()
}

/// The JSON body of the `index`th request the server received.
pub(crate) fn body(server: &InMemory, index: usize) -> Value {
    server
        .requests()
        .get(index)
        .and_then(RequestSpec::body)
        .cloned()
        .unwrap_or(Value::Null)
}

/// Builds a typed id from a literal.
#[expect(
    clippy::expect_used,
    reason = "a non-positive literal is a broken test"
)]
pub(crate) fn id<T: TryFrom<i32, Error: std::fmt::Debug>>(value: i32) -> T {
    T::try_from(value).expect("test ids are positive")
}

/// The paging of page `page` of `page_size` records, unsorted.
pub(crate) fn page(page: u32, page_size: u32) -> radarr_core::client::Paging {
    radarr_core::client::Paging {
        page: Some(page),
        page_size: Some(page_size),
        ..radarr_core::client::Paging::default()
    }
}
