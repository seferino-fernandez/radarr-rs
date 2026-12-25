//! Behaviour of the transport: the headers every request carries, redirects,
//! timeouts, error bodies, `Retry-After`, path and query encoding, multipart
//! uploads and streamed downloads, and the tracing events.
//!
//! Most tests send real HTTP to a `wiremock` server. Those of answers no HTTP
//! server gives, such as one cut short, use a raw socket, and those of the
//! request alone an in-memory Radarr.

use std::assert_matches;
use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use radarr_core::client::MovieListQuery;
use radarr_core::error::TimeoutKind;
use radarr_core::providers::Indexer;
use radarr_core::testing::Canned;
use radarr_core::{ApiError, Error, Method, RadarrClient, SecretString};
use reqwest::multipart::{Form, Part};
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::common;

const KEY: &str = "transport-test-key-9d41";

/// The User-Agent every request carries.
const USER_AGENT: &str = concat!("radarr-rs/", env!("CARGO_PKG_VERSION"));

/// A client for `base_url` with [`KEY`] and the given timeouts.
#[expect(clippy::expect_used, reason = "the test URLs and key are valid")]
fn client_with(base_url: &str, timeout: Duration, transfer_timeout: Duration) -> RadarrClient {
    RadarrClient::builder()
        .base_url(base_url)
        .api_key(SecretString::from(KEY))
        .timeout(timeout)
        .transfer_timeout(transfer_timeout)
        .build()
        .expect("the test settings build a client")
}

/// A client for `server` with the default timeouts.
fn client(server: &MockServer) -> RadarrClient {
    client_at(&server.uri())
}

/// A client for `base_url` with the default timeouts.
fn client_at(base_url: &str) -> RadarrClient {
    client_with(base_url, Duration::from_secs(30), Duration::from_secs(300))
}

/// The only request `server` received.
async fn only_request(server: &MockServer) -> wiremock::Request {
    let mut requests = server.received_requests().await.unwrap_or_default();
    assert_eq!(requests.len(), 1, "{requests:?}");
    requests.remove(0)
}

#[tokio::test]
async fn sends_the_api_key_header() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/system/status"))
        .and(header("X-Api-Key", KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .expect(1)
        .mount(&server)
        .await;
    let body: serde_json::Value = client(&server)
        .request(Method::GET, ["api", "v3", "system", "status"])
        .send()
        .await
        .expect("the authenticated request succeeds");
    assert_eq!(body, serde_json::json!({}));
}

#[tokio::test]
async fn a_supplied_http_client_sends_the_api_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/system/status"))
        .and(header("X-Api-Key", KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .expect(1)
        .mount(&server)
        .await;
    let client = RadarrClient::builder()
        .base_url(server.uri())
        .api_key(SecretString::from(KEY))
        .http_client(reqwest::Client::new())
        .build()
        .expect("the builder has every part");
    let shown = format!("{client:?}");
    assert!(!shown.contains(KEY), "{shown}");
    client
        .request(Method::GET, ["api", "v3", "system", "status"])
        .send_empty()
        .await
        .expect("the request carries the key");
}

#[tokio::test]
async fn sends_the_user_agent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/ping"))
        .and(header("User-Agent", USER_AGENT))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    let status = client(&server)
        .system()
        .ping_status()
        .await
        .expect("the request carries the User-Agent");
    assert_eq!(status, 200);
    assert!(USER_AGENT.starts_with("radarr-rs/"), "{USER_AGENT}");
}

#[tokio::test]
async fn a_429_carries_the_retry_after_seconds() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "17"))
        .mount(&server)
        .await;
    let err = client(&server)
        .request(Method::GET, ["api", "v3", "movie"])
        .send_empty()
        .await
        .expect_err("a 429 is an error");
    assert_matches!(
        err,
        Error::RateLimited { retry_after, .. } if retry_after == Duration::from_secs(17)
    );
}

#[tokio::test]
async fn a_429_without_a_readable_retry_after_falls_back_to_the_default() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/missing"))
        .respond_with(ResponseTemplate::new(429))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/unreadable"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "soon"))
        .mount(&server)
        .await;
    let client = client(&server);
    for route in ["missing", "unreadable"] {
        let err = client
            .request(Method::GET, [route])
            .send_empty()
            .await
            .expect_err("a 429 is an error");
        assert_matches!(
            err,
            Error::RateLimited { retry_after, .. } if retry_after == Duration::from_secs(60),
            "{route}"
        );
    }
}

#[tokio::test]
async fn a_429_with_an_http_date_waits_until_that_date() {
    let server = MockServer::start().await;
    let date = (Timestamp::now() + SignedDuration::from_hours(1))
        .strftime("%a, %d %b %Y %H:%M:%S GMT")
        .to_string();
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", date.as_str()))
        .mount(&server)
        .await;
    let err = client(&server)
        .request(Method::GET, ["api", "v3", "movie"])
        .send_empty()
        .await
        .expect_err("a 429 is an error");
    let Error::RateLimited { retry_after, .. } = err else {
        panic!("expected Error::RateLimited, got {err:?}");
    };
    assert!(
        (Duration::from_mins(50)..=Duration::from_hours(1)).contains(&retry_after),
        "{retry_after:?}"
    );
}

#[tokio::test]
async fn a_401_is_an_authentication_error_naming_the_key_sources() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    let err = client(&server)
        .request(Method::GET, ["api", "v3", "movie"])
        .send::<serde_json::Value>()
        .await
        .expect_err("a 401 is an error");
    assert_matches!(&err, Error::Authentication(_));
    assert_eq!(
        err.to_string(),
        "authentication failed; check RADARR_API_KEY, RADARR_API_KEY_FILE, \
         --api-key, or api_key in config.toml"
    );
}

#[tokio::test]
async fn an_unsuccessful_response_keeps_its_status_and_its_body() {
    for status in [301, 401, 403, 404, 409, 429, 500] {
        let body = format!(r#"{{ "message": "no",  "status": {status} }}"#);
        let (server, client) = common::server();
        server.fallback(Canned::status(status).text(body.clone()));
        for err in [
            client.tags().get(5.try_into().unwrap()).await.unwrap_err(),
            client.tags().list().await.unwrap_err(),
        ] {
            let response = err.response().expect("the response is kept");
            assert_eq!((response.status(), response.message()), (status, &*body));
            // It is shown once: as the message, or as the cause of one.
            let shown =
                std::iter::successors(Some(&err as &dyn std::error::Error), |error| error.source());
            let api_error = format!("API error ({status}): no");
            assert_eq!(
                shown.filter(|error| error.to_string() == api_error).count(),
                1,
                "{err:?}"
            );
        }
    }
}

#[tokio::test]
async fn a_status_with_its_own_error_keeps_what_arrived_of_its_body() {
    for (status, expected) in [
        ("302 Found", "Radarr redirected the request (HTTP 302)"),
        ("401 Unauthorized", "authentication failed"),
        ("403 Forbidden", "Radarr refused access"),
        ("404 Not Found", "Tag 5 not found."),
        ("429 Too Many Requests", "rate limited"),
    ] {
        let cut_short = common::raw_server(move |mut stream| {
            stream
                .write_all(unfinished(status).as_bytes())
                .expect("send the start of the answer");
        });
        let stalled =
            common::raw_server(move |stream| common::stall_after(stream, &unfinished(status)));
        for url in [cut_short, stalled] {
            let err = client_with(&url, Duration::from_millis(200), Duration::from_secs(300))
                .tags()
                .get(5.try_into().unwrap())
                .await
                .unwrap_err();
            assert!(err.to_string().starts_with(expected), "{status}: {err:?}");
            assert_eq!(err.response().expect("a response").message(), "[");
        }
    }
}

#[tokio::test]
async fn a_403_is_forbidden() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(403).set_body_string("no"))
        .mount(&server)
        .await;
    let err = client(&server)
        .request(Method::GET, ["api", "v3", "movie"])
        .send_empty()
        .await
        .expect_err("a 403 is an error");
    assert_matches!(err, Error::Forbidden(_));
}

#[tokio::test(start_paused = true)]
async fn a_slow_answer_is_a_request_timeout() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(30)))
        .mount(&server)
        .await;
    let err = client_with(
        &server.uri(),
        Duration::from_secs(1),
        Duration::from_secs(300),
    )
    .request(Method::GET, ["api", "v3", "movie"])
    .send_empty()
    .await
    .expect_err("the server answers after the timeout");
    assert_matches!(
        err,
        Error::Timeout {
            kind: TimeoutKind::Request
        }
    );
    assert!(err.outcome_unknown());
}

#[tokio::test(start_paused = true)]
async fn the_last_body_decides_the_timeout() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(30)))
        .mount(&server)
        .await;
    let client = client_with(
        &server.uri(),
        Duration::from_secs(1),
        Duration::from_secs(2),
    );
    let post = || client.request(Method::POST, ["api", "v3", "command"]);
    let body = serde_json::json!({"name": "Backup"});

    let json = post()
        .multipart(Form::new())
        .json(&body)
        .send_empty()
        .await
        .expect_err("the server answers after the timeout");
    assert_eq!(timeout_kind(&json), Some(TimeoutKind::Request), "{json:?}");
    let form = post()
        .json(&body)
        .multipart(Form::new())
        .send_empty()
        .await
        .expect_err("the server answers after the timeout");
    assert_eq!(timeout_kind(&form), Some(TimeoutKind::Transfer), "{form:?}");
}

#[tokio::test(start_paused = true)]
async fn a_slow_answer_to_a_download_is_a_transfer_timeout() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(30)))
        .mount(&server)
        .await;
    let mut sink = Vec::new();
    let err = client_with(
        &server.uri(),
        Duration::from_secs(60),
        Duration::from_secs(1),
    )
    .request(Method::GET, ["api", "v3", "system", "backup", "file"])
    .write_to(&mut sink)
    .await
    .expect_err("the server answers after the timeout");
    assert_matches!(
        err,
        Error::Timeout {
            kind: TimeoutKind::Transfer
        }
    );
}

/// The head of an HTTP response with `status` whose body never fully arrives.
fn unfinished(status: &str) -> String {
    format!("HTTP/1.1 {status}\r\ncontent-length: 100\r\n\r\n[")
}

/// The timeout `err` reports, if it is one.
fn timeout_kind(err: &Error) -> Option<TimeoutKind> {
    if let Error::Timeout { kind } = err {
        Some(*kind)
    } else {
        None
    }
}

#[tokio::test]
async fn an_error_body_that_stalls_reports_the_timeout_of_its_request() {
    let url = common::raw_server(|stream| common::stall_after(stream, &unfinished("500 Oops")));
    let ordinary = client_with(&url, Duration::from_millis(200), Duration::from_secs(300))
        .request(Method::GET, ["api", "v3", "movie"])
        .send_empty()
        .await
        .expect_err("the error body never ends");
    assert_eq!(
        timeout_kind(&ordinary),
        Some(TimeoutKind::Request),
        "{ordinary:?}"
    );

    let download = client_with(&url, Duration::from_secs(300), Duration::from_millis(200))
        .request(Method::GET, ["api", "v3", "system", "backup", "file"])
        .send_bytes()
        .await
        .expect_err("the error body never ends");
    assert_eq!(
        timeout_kind(&download),
        Some(TimeoutKind::Transfer),
        "{download:?}"
    );
}

#[tokio::test]
async fn a_download_cut_short_is_an_error_not_a_short_body() {
    let url = common::raw_server(|mut stream| {
        stream
            .write_all(unfinished("200 OK").as_bytes())
            .expect("send the start of the answer");
    });
    let client = client_at(&url);
    let download = || client.request(Method::GET, ["api", "v3", "system", "backup", "file"]);

    let whole = download()
        .send_bytes()
        .await
        .expect_err("99 of 100 bytes are missing");
    let mut sink = Vec::new();
    let streamed = download()
        .write_to(&mut sink)
        .await
        .expect_err("99 of 100 bytes are missing");
    for err in [whole, streamed] {
        assert_eq!(
            err.public_message(),
            "HTTP transport error: connection closed early",
            "{err:?}"
        );
    }
    assert_eq!(sink, b"[");
}

#[tokio::test]
async fn a_download_that_stalls_midway_is_a_transfer_timeout() {
    let url = common::raw_server(|stream| common::stall_after(stream, &unfinished("200 OK")));
    // Long enough for the first byte to arrive on a busy machine.
    let client = client_with(&url, Duration::from_secs(300), Duration::from_secs(1));
    let download = || client.request(Method::GET, ["api", "v3", "system", "backup", "file"]);

    let whole = download()
        .send_bytes()
        .await
        .expect_err("the body never ends");
    let mut sink = Vec::new();
    let streamed = download()
        .write_to(&mut sink)
        .await
        .expect_err("the body never ends");
    for err in [whole, streamed] {
        assert_eq!(timeout_kind(&err), Some(TimeoutKind::Transfer), "{err:?}");
    }
    assert_eq!(sink, b"[");
}

#[tokio::test]
async fn provider_test_results_that_stall_are_a_request_timeout() {
    let mut provider =
        Some("HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: 8\r\n\r\n{\"id\":2}");
    let one = common::raw_server(move |mut stream| {
        if let Some(provider) = provider.take() {
            stream
                .write_all(provider.as_bytes())
                .expect("send the provider");
        } else {
            common::stall_after(stream, &unfinished("400 Bad Request"));
        }
    });
    let all =
        common::raw_server(|stream| common::stall_after(stream, &unfinished("400 Bad Request")));
    let client = |url: &str| client_with(url, Duration::from_millis(200), Duration::from_secs(300));

    let one = client(&one)
        .providers::<Indexer>()
        .test(common::id(2))
        .await
        .expect_err("the failures never end");
    assert_eq!(timeout_kind(&one), Some(TimeoutKind::Request), "{one:?}");
    let all = client(&all)
        .providers::<Indexer>()
        .test_all()
        .await
        .expect_err("the results never end");
    assert_eq!(timeout_kind(&all), Some(TimeoutKind::Request), "{all:?}");
}

#[tokio::test]
async fn a_body_that_is_not_the_type_is_a_deserialization_error_without_its_values() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"id": "secret-value"})),
        )
        .mount(&server)
        .await;
    let err = client(&server)
        .tags()
        .get(common::id(1))
        .await
        .expect_err("a string id is not a TagResource");
    let Error::Deserialization { endpoint, source } = &err else {
        panic!("expected Error::Deserialization, got {err:?}");
    };
    assert_eq!(*endpoint, "/api/v3/tag/{id}");
    for text in [err.to_string(), source.to_string(), format!("{err:?}")] {
        assert!(!text.contains("secret-value"), "{text}");
    }
    assert_eq!(
        source.to_string(),
        "invalid type: string, expected i32 at line 1 column 20"
    );
}

#[tokio::test]
async fn a_raw_request_labels_its_deserialization_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string("[1"))
        .mount(&server)
        .await;
    let err = client(&server)
        .request(Method::GET, ["api", "v3", "tag"])
        .send::<Vec<i32>>()
        .await
        .expect_err("the body is cut short");
    assert_matches!(
        err,
        Error::Deserialization {
            endpoint: "raw request",
            ..
        }
    );
}

#[tokio::test]
async fn an_error_body_shows_its_json_message() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .respond_with(
            ResponseTemplate::new(400)
                .set_body_json(serde_json::json!({"message": "path is not valid"})),
        )
        .mount(&server)
        .await;
    let err = client(&server)
        .request(Method::PUT, ["api", "v3", "rootfolder"])
        .json(&serde_json::json!({"path": "nowhere"}))
        .send_empty()
        .await
        .expect_err("a 400 is an error");
    assert_matches!(&err, Error::Api(api) if api.status() == 400);
    assert_eq!(err.to_string(), "API error (400): path is not valid");
}

/// The [`ApiError`] a POST answered with `response` becomes, if it is one.
async fn api_error_for(server: &MockServer, response: ResponseTemplate) -> Option<ApiError> {
    Mock::given(method("POST"))
        .respond_with(response)
        .mount(server)
        .await;
    let result = client(server)
        .request(Method::POST, ["api", "v3", "indexer"])
        .send_empty()
        .await;
    result.err().and_then(|err| {
        if let Error::Api(api) = err {
            Some(api)
        } else {
            None
        }
    })
}

#[tokio::test]
async fn a_long_error_body_is_kept_whole_with_its_message() {
    let server = MockServer::start().await;
    let body = format!(
        r#"{{"stackTrace":"{}","message":"disk is full"}}"#,
        "x".repeat(100 * 1024)
    );
    let api = api_error_for(
        &server,
        ResponseTemplate::new(500).set_body_string(body.clone()),
    )
    .await
    .expect("an unsuccessful status is an Error::Api");
    assert_eq!(api.status(), 500);
    assert!(
        api.message() == body,
        "kept {} of {} bytes",
        api.message().len(),
        body.len()
    );
    assert_eq!(Error::Api(api).to_string(), "API error (500): disk is full");
}

#[tokio::test]
async fn an_error_body_is_kept_byte_for_byte() {
    let server = MockServer::start().await;
    let body = format!(
        r#"{{ "message" : "The Secret: Dare failed" ,"password":"hunter2","url":"http://u:p@h/?apikey={KEY}"}}"#
    );
    let api = api_error_for(
        &server,
        ResponseTemplate::new(400).set_body_string(body.clone()),
    )
    .await
    .expect("an unsuccessful status is an Error::Api");
    assert_eq!(api.message(), body);
    assert_eq!(
        Error::Api(api).to_string(),
        "API error (400): The Secret: Dare failed"
    );
}

#[tokio::test]
async fn an_empty_body_is_a_decode_error_for_send_and_ok_for_send_empty() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let client = client(&server);
    let err = client
        .request(Method::DELETE, ["api", "v3", "tag"])
        .segment(3)
        .send::<serde_json::Value>()
        .await
        .expect_err("an empty body is not JSON");
    assert_matches!(err, Error::Deserialization { .. });
    client
        .request(Method::DELETE, ["api", "v3", "tag"])
        .segment(3)
        .send_empty()
        .await
        .expect("send_empty ignores the empty body");
}

#[tokio::test]
async fn query_each_repeats_its_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;
    let files: Vec<serde_json::Value> = client(&server)
        .request(Method::GET, ["api", "v3", "moviefile"])
        .query_each("movieFileIds", [1, 2, 3])
        .query_opt("movieId", None::<i32>)
        .send()
        .await
        .expect("the request succeeds");
    assert_eq!(files, [] as [serde_json::Value; 0]);
    let request = only_request(&server).await;
    assert_eq!(
        request.url.query(),
        Some("movieFileIds=1&movieFileIds=2&movieFileIds=3")
    );
}

#[tokio::test]
async fn a_query_value_with_spaces_is_form_encoded_on_the_wire() {
    let server = MockServer::start().await;
    let title = "The Matrix 1999 Remastered 1080p.BluRay.x264-SPARKS";
    Mock::given(method("GET"))
        .and(path("/api/v3/parse"))
        .and(query_param("title", title))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"title": title})))
        .expect(1)
        .mount(&server)
        .await;
    client(&server)
        .parse()
        .title(title)
        .await
        .expect("the encoded title decodes back");
    let request = only_request(&server).await;
    let query = request.url.query().unwrap_or_default();
    assert!(
        !query.contains(' '),
        "spaces are percent- or plus-encoded on the wire: {query}"
    );
}

#[tokio::test]
async fn segment_percent_encodes_reserved_characters() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/tag/a%2Fb%3Fc%23d"))
        .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
        .expect(1)
        .mount(&server)
        .await;
    let text = client(&server)
        .request(Method::GET, ["api", "v3", "tag"])
        .segment("a/b?c#d")
        .send_text()
        .await
        .expect("the encoded path matches");
    assert_eq!(text, "ok");
    let request = only_request(&server).await;
    assert_eq!(request.url.path(), "/api/v3/tag/a%2Fb%3Fc%23d");
    assert_eq!(request.url.query(), None);
    assert_eq!(request.url.fragment(), None);
}

#[tokio::test]
async fn a_raw_request_percent_encodes_each_segment() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    client(&server)
        .request(Method::GET, ["api", "v3", "tag", "a/b"])
        .send_empty()
        .await
        .expect("the raw request succeeds");
    let request = only_request(&server).await;
    assert_eq!(request.url.path(), "/api/v3/tag/a%2Fb");
}

#[tokio::test]
async fn a_dot_segment_is_invalid_input_and_sends_nothing() {
    let server = MockServer::start().await;
    let client = client(&server);
    let raw = client
        .request(Method::GET, ["api", "v3", "..", "system", "status"])
        .send_empty()
        .await
        .expect_err("a `..` path segment is refused");
    let pushed = client
        .logs()
        .file("..")
        .await
        .expect_err("a `..` segment is refused");
    let dot = client
        .request(Method::GET, ["api", "v3", "tag"])
        .segment(".")
        .send_empty()
        .await
        .expect_err("a `.` segment is refused");
    for err in [raw, pushed, dot] {
        assert_matches!(err, Error::InvalidInput { field: "path", .. });
    }
    let sent = server.received_requests().await.unwrap_or_default();
    assert!(sent.is_empty(), "{sent:?}");
}

#[tokio::test]
async fn a_body_that_cannot_be_serialized_is_invalid_input_and_sends_nothing() {
    let (server, client) = common::server();
    // JSON object keys are strings, so a map with list keys has no JSON form.
    let unserializable = std::collections::BTreeMap::from([(vec![1], "value")]);
    let err = client
        .request(Method::POST, ["api", "v3", "command"])
        .json(&serde_json::json!({"name": "Backup"}))
        .json(&unserializable)
        .send_empty()
        .await
        .expect_err("the last body has no JSON form");
    let Error::InvalidInput { field, message } = &err else {
        panic!("expected Error::InvalidInput, got {err:?}");
    };
    assert_eq!(
        (*field, message.as_str()),
        ("body", "cannot be serialized as JSON: key must be a string")
    );
    assert_eq!(server.requests(), []);
}

/// The path segments `segment` was sent as below `/api/v3/tag`, decoded, or
/// `None` when the request was refused as an invalid path.
async fn sent_segments(segment: &str) -> Option<Vec<String>> {
    let (server, client) = common::server();
    let result = client
        .request(Method::DELETE, ["api", "v3", "tag"])
        .segment(segment)
        .send_empty()
        .await;
    let requests = server.requests();
    let Some(request) = requests.first() else {
        assert_matches!(
            result,
            Err(Error::InvalidInput { field: "path", .. }),
            "{segment:?}"
        );
        return None;
    };
    let path = request.path();
    Some(
        path.strip_prefix("/api/v3/tag")
            .unwrap_or(&path)
            .split('/')
            .skip(1)
            .map(|encoded| {
                // Form decoding gives `+` and `&` a meaning a path does not.
                let encoded = encoded.replace('+', "%2B").replace('&', "%26");
                let pair = format!("value={encoded}");
                url::form_urlencoded::parse(pair.as_bytes())
                    .map(|(_, value)| value.into_owned())
                    .collect()
            })
            .collect(),
    )
}

#[tokio::test]
async fn a_segment_the_url_would_drop_or_shorten_is_refused() {
    for segment in ["", ".", "..", "..\t", "\t..", ".\r.", ".\n", "\n", "a\nb"] {
        assert_eq!(sent_segments(segment).await, None, "{segment:?}");
    }
    let (server, client) = common::server();
    for first in ["", "\t"] {
        let err = client
            .request(Method::GET, [first])
            .send_empty()
            .await
            .expect_err("the segment would vanish from the path");
        assert_matches!(err, Error::InvalidInput { field: "path", .. }, "{first:?}");
    }
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn an_accepted_segment_is_sent_as_exactly_one_segment() {
    let literal = [
        "%2e%2e", ".%2E", "%2E", "\\", "..\\..", "a/b", "../x", "C:", "．．",
    ];
    for segment in literal {
        assert_eq!(
            sent_segments(segment).await,
            Some(vec![segment.to_owned()]),
            "{segment:?}"
        );
    }
    for character in ('\0'..='\u{ff}').chain(['\u{200b}', '\u{2028}', '\u{2029}', '\u{feff}']) {
        for segment in [
            format!("..{character}"),
            format!("{character}.."),
            format!(".{character}."),
            format!("a{character}b"),
        ] {
            if let Some(sent) = sent_segments(&segment).await {
                assert_eq!(sent, [segment]);
            }
        }
    }
}

#[tokio::test]
async fn an_encoded_dot_segment_stays_a_literal_segment() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    client_at(&format!("{}/radarr", server.uri()))
        .request(Method::GET, ["api", "%2e%2e", "tag"])
        .segment("%2e%2e")
        .send_empty()
        .await
        .expect("an encoded dot segment is sent as is");
    let request = only_request(&server).await;
    assert_eq!(request.url.path(), "/radarr/api/%252e%252e/tag/%252e%252e");
}

#[tokio::test]
async fn paths_join_a_base_url_path_prefix() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/radarr/ping"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    let status = client_at(&format!("{}/radarr/", server.uri()))
        .system()
        .ping_status()
        .await
        .expect("the prefixed path matches");
    assert_eq!(status, 200);
}

#[tokio::test]
async fn multipart_sends_a_form_data_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v3/system/backup/restore/upload"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"done".to_vec()))
        .mount(&server)
        .await;
    let form = Form::new().part(
        "restore",
        Part::bytes(b"zip-bytes".to_vec()).file_name("backup.zip"),
    );
    let body = client(&server)
        .request(
            Method::POST,
            ["api", "v3", "system", "backup", "restore", "upload"],
        )
        .multipart(form)
        .send_bytes()
        .await
        .expect("the upload succeeds");
    assert_eq!(body.as_ref(), b"done");
    let request = only_request(&server).await;
    let content_type = request
        .headers
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    assert!(
        content_type.starts_with("multipart/form-data; boundary="),
        "{content_type}"
    );
    let sent = String::from_utf8_lossy(&request.body);
    assert!(
        sent.contains(r#"Content-Disposition: form-data; name="restore"; filename="backup.zip""#),
        "{sent}"
    );
    assert!(sent.contains("zip-bytes"), "{sent}");
}

/// Asserts `haystack` contains `needle` as a contiguous byte run.
fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[tokio::test]
async fn backup_restore_upload_sends_the_archive_as_multipart_with_its_file_name() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v3/system/backup/restore/upload"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"restartRequired": true})),
        )
        .expect(1)
        .mount(&server)
        .await;

    let archive = b"PK\x03\x04synthetic-archive-bytes\x00\xff".to_vec();
    let response = client(&server)
        .backups()
        .restore_upload("radarr_backup.zip", std::io::Cursor::new(archive.clone()))
        .await
        .expect("the upload succeeds");
    assert_eq!(response.restart_required, Some(true));

    let request = only_request(&server).await;
    let content_type = request
        .headers
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    assert!(
        content_type.starts_with("multipart/form-data; boundary="),
        "content-type: {content_type}"
    );
    assert!(
        contains_bytes(&request.body, br#"filename="radarr_backup.zip""#),
        "body: {}",
        String::from_utf8_lossy(&request.body)
    );
    assert!(contains_bytes(&request.body, br#"name="restore""#));
    assert!(contains_bytes(
        &request.body,
        b"Content-Type: application/octet-stream"
    ));
    assert!(contains_bytes(&request.body, &archive));
    assert_eq!(request.url.query(), None);
}

#[tokio::test]
async fn a_redirect_to_another_origin_is_not_followed() {
    let server = MockServer::start().await;
    let elsewhere = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .mount(&elsewhere)
        .await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{}/api/v3/movie", elsewhere.uri())),
        )
        .mount(&server)
        .await;
    let err = client(&server)
        .request(Method::GET, ["api", "v3", "movie"])
        .send::<serde_json::Value>()
        .await
        .expect_err("a redirect is an error");
    assert_matches!(err, Error::Redirected { response, .. } if response.status() == 302);
    let forwarded = elsewhere.received_requests().await.unwrap_or_default();
    assert!(forwarded.is_empty(), "{forwarded:?}");
}

#[tokio::test]
async fn a_301_is_redirected_for_send_empty_and_ping_status() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(301).insert_header("Location", "/radarr/ping"))
        .mount(&server)
        .await;
    let client = client(&server);
    let err = client
        .request(Method::GET, ["api", "v3", "tag"])
        .send_empty()
        .await
        .expect_err("a redirect is an error");
    assert_matches!(err, Error::Redirected { response, .. } if response.status() == 301);
    let ping_err = client
        .system()
        .ping_status()
        .await
        .expect_err("a redirect is an error");
    assert_matches!(&ping_err, Error::Redirected { response, .. } if response.status() == 301);
    assert_eq!(
        ping_err.to_string(),
        format!(
            "Radarr redirected the request (HTTP 301) to {}/radarr/ping; \
             set base_url to the final URL",
            server.uri()
        )
    );
}

#[tokio::test]
async fn a_redirect_location_hides_its_query_and_userinfo() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            "https://admin:hunter2@proxy.example/radarr/?apikey=secret#frag",
        ))
        .mount(&server)
        .await;
    let err = client(&server)
        .request(Method::GET, ["api", "v3", "movie"])
        .send_text()
        .await
        .expect_err("a redirect is an error");
    let shown = err.to_string();
    for hidden in ["secret", "apikey", "admin", "hunter2", "frag"] {
        assert!(!shown.contains(hidden), "{hidden}: {shown}");
    }
    assert_eq!(
        shown,
        "Radarr redirected the request (HTTP 302) to https://proxy.example/radarr/; \
         set base_url to the final URL"
    );
}

#[test]
fn debug_output_never_contains_the_api_key() {
    let client = client_at("http://localhost:7878");
    let client_debug = format!("{client:?}");
    assert!(!client_debug.contains(KEY), "{client_debug}");
    assert!(client_debug.contains("x-api-key"), "{client_debug}");
    let request = client.request(Method::GET, ["api", "v3", "movie"]);
    let request_debug = format!("{request:?}");
    assert!(!request_debug.contains(KEY), "{request_debug}");
    assert!(request_debug.contains("x-api-key"), "{request_debug}");
}

#[tokio::test]
async fn write_to_streams_the_body_into_the_writer() {
    let server = MockServer::start().await;
    let body: Vec<u8> = (0..1_048_576_u32)
        .map(|i| u8::try_from(i % 251).unwrap_or_default())
        .collect();
    Mock::given(method("GET"))
        .and(path("/api/v3/system/backup/file"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone()))
        .mount(&server)
        .await;
    let mut sink = Vec::new();
    let written = client(&server)
        .request(Method::GET, ["api", "v3", "system", "backup", "file"])
        .write_to(&mut sink)
        .await
        .expect("the download succeeds");
    assert_eq!(written, 1_048_576);
    assert!(sink == body, "the written bytes differ from the body");
}

#[tokio::test]
async fn write_to_reports_an_unsuccessful_status_and_writes_nothing() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
        .mount(&server)
        .await;
    let mut sink = Vec::new();
    let err = client(&server)
        .request(Method::GET, ["api", "v3", "system", "backup", "file"])
        .write_to(&mut sink)
        .await
        .expect_err("a 500 is an error");
    assert_matches!(&err, Error::Api(api) if api.status() == 500);
    assert_eq!(sink, [] as [u8; 0]);
}

#[tokio::test]
async fn write_to_reports_a_failing_writer_as_an_io_error() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/system/backup/file",
        Canned::ok().body("archive"),
    );
    let download = || client.request(Method::GET, ["api", "v3", "system", "backup", "file"]);
    // The other end is dropped at once, so every write fails.
    let closed_pipe = || tokio::io::duplex(64).0;

    let on_write = download()
        .write_to(&mut closed_pipe())
        .await
        .expect_err("the pipe is closed");
    // The buffer takes the whole body, so only the final flush fails.
    let on_flush = download()
        .write_to(&mut tokio::io::BufWriter::new(closed_pipe()))
        .await
        .expect_err("the pipe is closed");
    for err in [on_write, on_flush] {
        let Error::Io(cause) = &err else {
            panic!("expected Error::Io, got {err:?}");
        };
        assert_eq!(cause.kind(), std::io::ErrorKind::BrokenPipe);
    }
}

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Captured {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap_or_else(PoisonError::into_inner)).into_owned()
    }

    /// A debug-level subscriber writing into this capture.
    fn subscriber(&self) -> impl tracing::Subscriber + Send + Sync + use<> {
        let writer = self.clone();
        tracing_subscriber::fmt()
            .with_ansi(false)
            .with_max_level(tracing::Level::DEBUG)
            .with_writer(move || writer.clone())
            .finish()
    }
}

#[tokio::test]
async fn the_debug_event_names_the_route_and_elapsed_ms_but_never_the_query() {
    const QUERY_KEY: &str = "query-key-5be0";
    let captured = Captured::default();
    let _guard = tracing::subscriber::set_default(captured.subscriber());

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;
    let client = client(&server);
    client
        .request(Method::GET, ["api", "v3", "movie"])
        .query("apikey", QUERY_KEY)
        .send_empty()
        .await
        .expect("the raw request succeeds");
    client
        .movies()
        .list(MovieListQuery::default())
        .await
        .expect("the typed request succeeds");
    client
        .movies()
        .lookup(QUERY_KEY)
        .await
        .expect("the typed request with a query succeeds");

    let logged = captured.text();
    let events: Vec<&str> = logged
        .lines()
        .filter(|line| line.contains("request completed"))
        .collect();
    assert_eq!(events.len(), 3, "{logged}");
    assert!(events[0].contains(r#"route="raw request""#), "{logged}");
    assert!(events[1].contains(r#"route="/api/v3/movie""#), "{logged}");
    assert!(
        events[2].contains(r#"route="/api/v3/movie/lookup""#),
        "{logged}"
    );
    for event in events {
        assert!(event.contains("method=GET"), "{event}");
        assert!(event.contains("status=200"), "{event}");
        assert!(event.contains("elapsed_ms="), "{event}");
    }
    assert!(!logged.contains(QUERY_KEY), "{logged}");
    assert!(!logged.contains("apikey"), "{logged}");
}

/// The error a GET to `url` that expects JSON ends in.
#[expect(
    clippy::expect_used,
    reason = "every caller's server fails the request"
)]
async fn failure_at(url: &str) -> Error {
    client_at(url)
        .request(Method::GET, ["api", "v3", "movie"])
        .send::<serde_json::Value>()
        .await
        .expect_err("the server gives no usable answer")
}

#[tokio::test]
async fn a_connection_closed_early_is_named() {
    let unanswered = common::raw_server(drop);
    let cut_short = common::raw_server(|mut stream| {
        stream
            .write_all(unfinished("200 OK").as_bytes())
            .expect("send the start of the answer");
    });
    for url in [unanswered, cut_short] {
        let err = failure_at(&url).await;
        assert_eq!(
            err.public_message(),
            "HTTP transport error: connection closed early",
            "{err:?}"
        );
        assert!(err.outcome_unknown(), "{err:?}");
    }
}

#[tokio::test]
async fn a_reset_connection_is_named() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("a bound address");
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("a connection");
        // Closing a socket that holds unread bytes resets it.
        stream.peek(&mut [0]).expect("the request arrives");
    });
    let err = failure_at(&format!("http://{address}")).await;
    assert_eq!(
        err.public_message(),
        "HTTP transport error: connection reset",
        "{err:?}"
    );
}

#[tokio::test]
async fn an_answer_that_is_not_http_keeps_its_cause_as_source() {
    let url = common::raw_server(|mut stream| {
        stream
            .write_all(b"SSH-2.0-OpenSSH_9.9\r\n")
            .expect("send the greeting");
    });
    let err = failure_at(&url).await;
    assert_eq!(err.public_message(), "HTTP transport error");
    let mut causes = Vec::new();
    let mut next = std::error::Error::source(&err);
    while let Some(cause) = next {
        causes.push(cause.to_string());
        next = cause.source();
    }
    assert!(
        causes.contains(&"invalid HTTP version parsed".to_owned()),
        "{causes:?}"
    );
    assert!(!causes.concat().contains("127.0.0.1"), "{causes:?}");
}

#[tokio::test]
async fn a_failed_send_logs_the_public_message() {
    let captured = Captured::default();
    let _guard = tracing::subscriber::set_default(captured.subscriber());

    let err = client_at("http://127.0.0.1:9")
        .system()
        .ping_status()
        .await
        .expect_err("nothing listens on the port");
    let logged = captured.text();
    let event = logged
        .lines()
        .find(|line| line.contains("request failed"))
        .unwrap_or_else(|| panic!("no failure event in {logged}"));
    assert!(event.contains(r#"route="/ping""#), "{event}");
    assert!(event.contains("elapsed_ms="), "{event}");
    assert!(
        event.contains(&format!("error={}", err.public_message())),
        "{event}"
    );
    assert!(!event.contains("127.0.0.1"), "{event}");
}
