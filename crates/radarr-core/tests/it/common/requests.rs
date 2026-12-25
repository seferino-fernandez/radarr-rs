//! An in-memory Radarr, a client on it, and assertions on the requests it
//! received.

use radarr_core::testing::{InMemory, RequestSpec};
use radarr_core::{Method, RadarrClient, SecretString};

/// The API key of every client [`client`] builds.
const KEY: &str = "test-key";

/// A client whose requests `server` records and answers.
#[expect(
    clippy::expect_used,
    reason = "a fixed test key always builds a client"
)]
pub(crate) fn client(server: &InMemory) -> RadarrClient {
    RadarrClient::builder()
        .api_key(SecretString::from(KEY))
        .transport(server.clone())
        .build()
        .expect("the test key builds a client")
}

/// An empty in-memory server and a client on it.
pub(crate) fn server() -> (InMemory, RadarrClient) {
    let server = InMemory::new();
    let client = client(&server);
    (server, client)
}

/// The requests `server` received for `method` and the encoded `path`.
pub(crate) fn sent_to(server: &InMemory, method: &Method, path: &str) -> Vec<RequestSpec> {
    server
        .requests()
        .into_iter()
        .filter(|request| request.method() == method && request.path() == path)
        .collect()
}

/// The only request `server` received for `method` + `path`.
#[expect(
    clippy::panic,
    reason = "a missing or repeated request is a failed test"
)]
#[track_caller]
fn only_request(server: &InMemory, method: &str, path: &str) -> RequestSpec {
    let requests = server.requests();
    let mut matching = requests
        .iter()
        .filter(|request| request.method().as_str() == method && request.path() == path);
    match (matching.next(), matching.next()) {
        (Some(request), None) => request.clone(),
        _ => panic!("expected one {method} {path} request; got {requests:?}"),
    }
}

/// The JSON body of the only request `server` received for `method` and
/// `path`; `Value::Null` when it had none.
#[track_caller]
pub(crate) fn body_of(server: &InMemory, method: &Method, path: &str) -> serde_json::Value {
    only_request(server, method.as_str(), path)
        .body()
        .cloned()
        .unwrap_or_default()
}

/// Asserts that `server` received one request for `method` + `path`, with
/// exactly the `expected` query pairs in the order the request appends them.
/// An empty `expected` means no query at all.
#[track_caller]
pub(crate) fn assert_query(server: &InMemory, method: &str, path: &str, expected: &[(&str, &str)]) {
    let request = only_request(server, method, path);
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    assert_eq!(
        request.query(),
        expected.as_slice(),
        "{method} {path} query pairs differ in {request:?}"
    );
}

/// Builds an identifier newtype from a literal the test knows is positive.
#[expect(
    clippy::expect_used,
    reason = "a non-positive literal is a broken test"
)]
pub(crate) fn id<T>(value: i32) -> T
where
    T: TryFrom<i32>,
    T::Error: std::fmt::Debug,
{
    T::try_from(value).expect("test ids are positive")
}

/// Asserts that `server` received exactly `count` requests for `method` +
/// `path`.
#[track_caller]
pub(crate) fn assert_count(server: &InMemory, method: &Method, path: &str, count: usize) {
    assert_eq!(
        sent_to(server, method, path).len(),
        count,
        "{method} {path} request count; got {:?}",
        server.requests()
    );
}

/// Asserts that `server` received one request for `method` + `path`, with
/// the JSON body `expected`.
#[track_caller]
pub(crate) fn assert_body(
    server: &InMemory,
    method: &Method,
    path: &str,
    expected: &serde_json::Value,
) {
    let request = only_request(server, method.as_str(), path);
    assert_eq!(request.body(), Some(expected), "{method} {path} body");
}

/// Asserts that `server` received one request for `method` + `path`, with a
/// JSON body containing `expected`: each key of an expected object is
/// present with a matching value, and arrays match element by element.
#[track_caller]
pub(crate) fn assert_partial_body(
    server: &InMemory,
    method: &Method,
    path: &str,
    expected: &serde_json::Value,
) {
    let body = body_of(server, method, path);
    assert!(
        contains(&body, expected),
        "{method} {path} body {body} does not contain {expected}"
    );
}

/// True when `actual` holds everything in `expected`.
fn contains(actual: &serde_json::Value, expected: &serde_json::Value) -> bool {
    use serde_json::Value;
    match (actual, expected) {
        (Value::Object(actual), Value::Object(expected)) => expected.iter().all(|(key, value)| {
            actual
                .get(key)
                .is_some_and(|present| contains(present, value))
        }),
        (Value::Array(actual), Value::Array(expected)) => {
            actual.len() >= expected.len()
                && actual
                    .iter()
                    .zip(expected)
                    .all(|(present, value)| contains(present, value))
        }
        _ => actual == expected,
    }
}

/// Asserts that `server` received one request for `method` + `path`, with
/// the query pair `key=value`, or no `key` at all when `value` is `None`.
#[track_caller]
pub(crate) fn assert_query_param(
    server: &InMemory,
    method: &Method,
    path: &str,
    key: &str,
    value: Option<&str>,
) {
    let request = only_request(server, method.as_str(), path);
    let values: Vec<&str> = request
        .query()
        .iter()
        .filter(|(name, _)| name == key)
        .map(|(_, present)| present.as_str())
        .collect();
    match value {
        Some(value) => assert!(
            values.contains(&value),
            "{method} {path} lacks {key}={value}: {request:?}"
        ),
        None => assert!(
            values.is_empty(),
            "{method} {path} carries {key}: {request:?}"
        ),
    }
}
