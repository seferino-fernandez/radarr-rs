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

/// The JSON body of the only request `server` received for `method` and
/// `path`; `Value::Null` when it had none.
pub(crate) fn body_of(server: &InMemory, method: &Method, path: &str) -> serde_json::Value {
    let requests = sent_to(server, method, path);
    assert_eq!(
        requests.len(),
        1,
        "expected one {method} {path} request, got {:?}",
        server.requests()
    );
    requests
        .first()
        .and_then(RequestSpec::body)
        .cloned()
        .unwrap_or_default()
}

/// Asserts that every request `server` received for `method` + `path`
/// carries exactly the `expected` query pairs, compared in order (the order
/// the request appends them). An empty `expected` means no query at all.
/// Panics showing every request on a mismatch, and when no request matched
/// `method` + `path`.
pub(crate) fn assert_query(server: &InMemory, method: &str, path: &str, expected: &[(&str, &str)]) {
    let requests = server.requests();
    let matching: Vec<&RequestSpec> = requests
        .iter()
        .filter(|request| request.method().as_str() == method && request.path() == path)
        .collect();
    assert!(
        !matching.is_empty(),
        "no {method} {path} request received; got {requests:?}"
    );
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    for request in matching {
        assert_eq!(
            request.query(),
            expected.as_slice(),
            "{method} {path} query pairs differ in {request:?}"
        );
    }
}

/// `resource` as shown: passed through [`radarr_core::Redacted`] and read back,
/// as a caller does with output it copies into a write. `None` when either
/// step fails.
pub(crate) fn shown<R: serde::Serialize + serde::de::DeserializeOwned>(resource: &R) -> Option<R> {
    let value = radarr_core::Redacted::new(resource, &radarr_core::Secrets::default())
        .ok()?
        .into_value();
    serde_json::from_value(value).ok()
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

/// Adds `key` to `extra`, including a key a model types, as a hand-built
/// body can hold it: `UnknownFields` is built only by deserializing.
#[expect(
    clippy::expect_used,
    reason = "a JSON object always round-trips through UnknownFields"
)]
pub(crate) fn insert_extra(
    extra: &mut radarr_core::models::UnknownFields,
    key: impl Into<String>,
    value: serde_json::Value,
) {
    let mut map: serde_json::Map<String, serde_json::Value> = extra
        .iter()
        .map(|(name, kept)| (name.clone(), kept.clone()))
        .collect();
    map.insert(key.into(), value);
    *extra = serde_json::from_value(serde_json::Value::Object(map))
        .expect("an object deserializes as UnknownFields");
}

/// The requests `server` received for `method` + `path`, asserting there
/// was at least one.
#[track_caller]
fn matching(server: &InMemory, method: &Method, path: &str) -> Vec<RequestSpec> {
    let requests = sent_to(server, method, path);
    assert!(
        !requests.is_empty(),
        "no {method} {path} request received; got {:?}",
        server.requests()
    );
    requests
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

/// Asserts that every request `server` received for `method` + `path` had
/// the JSON body `expected`.
#[track_caller]
pub(crate) fn assert_body(
    server: &InMemory,
    method: &Method,
    path: &str,
    expected: &serde_json::Value,
) {
    for request in matching(server, method, path) {
        assert_eq!(request.body(), Some(expected), "{method} {path} body");
    }
}

/// Asserts that every request `server` received for `method` + `path` had a
/// JSON body containing `expected`: each key of an expected object is
/// present with a matching value, and arrays match element by element.
#[track_caller]
pub(crate) fn assert_partial_body(
    server: &InMemory,
    method: &Method,
    path: &str,
    expected: &serde_json::Value,
) {
    for request in matching(server, method, path) {
        let body = request.body().cloned().unwrap_or_default();
        assert!(
            contains(&body, expected),
            "{method} {path} body {body} does not contain {expected}"
        );
    }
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

/// Asserts that every request `server` received for `method` + `path`
/// carried the query pair `key=value`, or no `key` at all when `value` is
/// `None`.
#[track_caller]
pub(crate) fn assert_query_param(
    server: &InMemory,
    method: &Method,
    path: &str,
    key: &str,
    value: Option<&str>,
) {
    for request in matching(server, method, path) {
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
}
