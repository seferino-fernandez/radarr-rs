//! The text of a failed tool call: the core error's public message, what
//! Radarr said or why the connection failed, and a next step, never a whole
//! cause chain or a submitted value.

use std::error::Error as _;

use radarr_catalog::Failure;
use radarr_core::{ApiError, Error};
use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::Value;

use super::arguments::reason;

/// Starts the text of a not-found error, so the call pipeline can name the
/// list tool that finds valid ids.
pub(super) const NOT_FOUND: &str = "not_found: ";

/// The tool error of a call its client cancelled before its request was sent.
pub(super) const CANCELLED: &str = "cancelled: the call was cancelled before its request was sent";

/// The tool error with `message`.
pub(super) fn tool_error(message: String) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message)])
}

/// The message refusing arguments an operation cannot use. A body that does
/// not decode names what serde expected, never the submitted value.
pub(super) fn refusal(failure: &Failure) -> String {
    match failure {
        Failure::Core(error) => render(error),
        Failure::Serialize { field, source } => {
            format!("invalid_arguments: {field}: {}", reason(source))
        }
    }
}

/// The message of a call that failed with `error`.
pub(super) fn render(error: &Error) -> String {
    if let Error::InvalidInput { field, message } = error {
        return format!("invalid_arguments: {field}: {message}");
    }
    if let Error::PartialBulkDelete {
        deleted_ids,
        source,
    } = error
    {
        // The reason comes first, so that a cut leaves out ids and not the reason.
        return format!(
            "bulk delete failed: {}; it had already deleted ids {:?}",
            render(source),
            deleted_ids.iter().map(|id| id.get()).collect::<Vec<_>>()
        );
    }
    if matches!(error, Error::Cancelled) {
        return CANCELLED.to_owned();
    }
    let message = match (error, error.response()) {
        (Error::Api(api), _) => api_message(api),
        (Error::Http(_), _) => transport_message(error),
        // Radarr's words come last, so that a cut leaves out them and not ours.
        (_, Some(response)) if !response.message().trim().is_empty() => {
            format!("{}; {}", error.public_message(), api_message(response))
        }
        _ => error.public_message().into_owned(),
    };
    if error.is_not_found() {
        format!("{NOT_FOUND}{message}")
    } else if error.outcome_unknown() {
        format!("{message}; the request may have reached Radarr, so list before retrying")
    } else {
        message
    }
}

/// The public message of a transport failure, which names its cause; for a
/// cause core has no name for, the innermost one in the HTTP library's words.
/// Core has already removed the URL from it.
fn transport_message(error: &Error) -> String {
    let message = error.public_message();
    let unnamed = message == error.to_string();
    let innermost = std::iter::successors(error.source(), |&cause| cause.source()).last();
    match innermost {
        Some(cause) if unnamed => format!("{message}: {cause}"),
        _ => message.into_owned(),
    }
}

/// `API error (<status>)` and what Radarr said: its own message when the body
/// has one, else the whole body.
fn api_message(api: &ApiError) -> String {
    let status = api.status();
    let body = api.message();
    match upstream_message(body) {
        Some(message) => format!("API error ({status}): {message}"),
        None if body.trim().is_empty() => format!("API error ({status})"),
        None => format!("API error ({status}): {body}"),
    }
}

/// The message in a JSON error body: each `propertyName: errorMessage` of a
/// validation-failure array, each `field: message` under `errors`, or its
/// `message`, `detail` or `error` (text, or an object's `message`), else its
/// `title`. `None` when the body has none, or has a refusal this cannot read.
fn upstream_message(body: &str) -> Option<String> {
    let parsed: Value = serde_json::from_str(body).ok()?;
    if let Value::Array(failures) = &parsed {
        return joined(failures.iter().map(|failure| {
            let message = text(failure.get("errorMessage")?)?;
            let property = failure.get("propertyName").and_then(Value::as_str);
            Some(refused_field(property.unwrap_or_default(), message))
        }));
    }
    if let Some(errors) = parsed.get("errors").filter(|errors| !is_empty(errors)) {
        return field_errors(errors);
    }
    ["message", "detail", "error", "title"]
        .into_iter()
        .filter_map(|key| parsed.get(key))
        .find_map(|value| text(value).or_else(|| text(value.get("message")?)))
        .map(str::to_owned)
}

/// Each `field: message` in the `errors` of a problem body, where a field has
/// one message or a list of them.
fn field_errors(errors: &Value) -> Option<String> {
    joined(errors.as_object()?.iter().flat_map(|(field, messages)| {
        let messages = messages
            .as_array()
            .map_or(std::slice::from_ref(messages), Vec::as_slice);
        messages
            .iter()
            .map(|message| Some(refused_field(field, text(message)?)))
    }))
}

/// Whether `value` is null or a collection that holds nothing.
fn is_empty(value: &Value) -> bool {
    value.is_null()
        || value.as_array().is_some_and(Vec::is_empty)
        || value.as_object().is_some_and(serde_json::Map::is_empty)
}

/// The text of `value`, unless it is blank.
fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.trim().is_empty())
}

/// `field: message`, or `message` alone when it names no field.
fn refused_field(field: &str, message: &str) -> String {
    if field.is_empty() {
        message.to_owned()
    } else {
        format!("{field}: {message}")
    }
}

/// The `messages` separated by semicolons; `None` when there are none or one
/// could not be read, so that no part of a body is left out silently.
fn joined(messages: impl Iterator<Item = Option<String>>) -> Option<String> {
    let messages: Vec<String> = messages.collect::<Option<_>>()?;
    (!messages.is_empty()).then(|| messages.join("; "))
}

#[cfg(test)]
mod tests {
    use radarr_catalog::Failure;
    use radarr_core::testing::Canned;
    use radarr_core::{ApiError, Error, Method, RadarrClient, SecretString};
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use crate::tools::test_support::Radarr;

    use super::{refusal, render};

    /// The error the client returns when Radarr answers `status` with `body`.
    async fn api_error(status: u16, body: impl Into<String>) -> Error {
        let server = Radarr::new();
        server.fallback(Canned::status(status).text(body));
        server
            .client()
            .request(Method::GET, ["api", "v3", "movie"])
            .send_empty()
            .await
            .unwrap_err()
    }

    #[tokio::test]
    async fn an_api_400_surfaces_its_message_but_never_the_raw_body() {
        let body = json!({
            "message": "Path is not valid",
            "attemptedValue": "SENTINEL-VALUE",
            "stack": "at Radarr.Api SENTINEL-STACK",
        });
        let message = render(&api_error(400, body.to_string()).await);
        assert_eq!(message, "API error (400): Path is not valid");
    }

    #[tokio::test]
    async fn detail_error_and_nested_error_messages_are_surfaced() {
        for (body, expected) in [
            (
                json!({"detail": "Bad detail"}),
                "API error (422): Bad detail",
            ),
            (json!({"error": "Bad error"}), "API error (422): Bad error"),
            (
                json!({"error": {"message": "Nested", "code": "SENTINEL"}}),
                "API error (422): Nested",
            ),
        ] {
            assert_eq!(render(&api_error(422, body.to_string()).await), expected);
        }
    }

    #[tokio::test]
    async fn a_validation_array_surfaces_each_message_without_attempted_values() {
        let body = json!([
            {"propertyName": "Path", "errorMessage": "Invalid path", "attemptedValue": "SENTINEL"},
            {"propertyName": "RootFolderPath", "errorMessage": "Does not exist"},
        ]);
        assert_eq!(
            render(&api_error(400, body.to_string()).await),
            "API error (400): Path: Invalid path; RootFolderPath: Does not exist"
        );
    }

    #[tokio::test]
    async fn a_problem_body_surfaces_each_refused_field_before_its_title() {
        let title = "One or more validation errors occurred.";
        for (body, expected) in [
            (
                json!({"title": title, "errors": {"id": ["Too low.", "Taken."], "path": "Bad."}}),
                "API error (400): id: Too low.; id: Taken.; path: Bad.",
            ),
            (
                json!({"title": title, "errors": {"": ["A request body is required."]}}),
                "API error (400): A request body is required.",
            ),
            (
                json!({"title": title, "errors": {}}),
                "API error (400): One or more validation errors occurred.",
            ),
            (
                json!({"title": title, "detail": "Bad detail"}),
                "API error (400): Bad detail",
            ),
        ] {
            assert_eq!(render(&api_error(400, body.to_string()).await), expected);
        }
    }

    #[tokio::test]
    async fn a_body_without_a_known_message_is_shown_whole() {
        for body in [
            "<h1>Bad gateway</h1>",
            r#"{"code":7}"#,
            r#"[{"code":7}]"#,
            r#""boom""#,
        ] {
            assert_eq!(
                render(&api_error(502, body).await),
                format!("API error (502): {body}")
            );
        }
        for empty in ["", " \n"] {
            assert_eq!(render(&api_error(502, empty).await), "API error (502)");
        }
    }

    #[tokio::test]
    async fn a_body_with_an_entry_that_has_no_readable_message_is_shown_whole() {
        for body in [
            r#"[{"propertyName":"Label","errorMessage":"taken"},{"propertyName":"Path","message":"bad"}]"#,
            r#"{"title":"Invalid","errors":{"label":["taken"],"count":[1]}}"#,
            r#"{"title":"Invalid","errors":{"label":[]}}"#,
            r#"{"title":"Invalid","errors":["taken"]}"#,
            r#"{"message":""}"#,
        ] {
            assert_eq!(
                render(&api_error(400, body).await),
                format!("API error (400): {body}")
            );
        }
        let blank = r#"{"message":"","detail":"disk full","errors":null}"#;
        assert_eq!(
            render(&api_error(400, blank).await),
            "API error (400): disk full"
        );
    }

    #[tokio::test]
    async fn a_long_message_is_kept_whole() {
        let long = "é".repeat(2048);
        let body = json!({"message": long}).to_string();
        assert_eq!(
            render(&api_error(400, body).await),
            format!("API error (400): {long}")
        );
    }

    #[tokio::test]
    async fn the_upstream_message_is_returned_as_radarr_sent_it() {
        let body = json!({"message": "The Secret: Dare failed at http://host/x?apikey=hunter2"});
        assert_eq!(
            render(&api_error(500, body.to_string()).await),
            "API error (500): The Secret: Dare failed at http://host/x?apikey=hunter2"
        );
    }

    #[tokio::test]
    async fn not_found_is_marked_for_the_list_tool_hint() {
        let typed = |body: &str| {
            render(&Error::NotFound {
                kind: "Tag",
                id: "5".into(),
                response: ApiError::new(404, body),
            })
        };
        assert_eq!(typed(""), "not_found: Tag 5 not found.");
        assert_eq!(
            typed(r#"{"message":"NotFound"}"#),
            "not_found: Tag 5 not found.; API error (404): NotFound"
        );
        let api = render(&api_error(404, "").await);
        assert_eq!(api, "not_found: API error (404)");
    }

    #[tokio::test]
    async fn an_error_with_advice_of_our_own_ends_with_what_radarr_said() {
        for (status, body, expected) in [
            (
                401,
                r#"{"error":"Unauthorized"}"#,
                "API error (401): Unauthorized",
            ),
            (
                403,
                "blocked by the proxy",
                "API error (403): blocked by the proxy",
            ),
            (
                429,
                r#"{"message":"slow down"}"#,
                "API error (429): slow down",
            ),
            (302, "Found: /login", "API error (302): Found: /login"),
        ] {
            let error = api_error(status, body).await;
            let message = render(&error);
            assert_eq!(message, format!("{}; {expected}", error.public_message()));
        }
    }

    #[test]
    fn an_unknown_outcome_says_to_list_before_retrying() {
        let message = render(&Error::Timeout {
            kind: radarr_core::error::TimeoutKind::Request,
        });
        assert!(
            message.ends_with("; the request may have reached Radarr, so list before retrying"),
            "{message}"
        );
        let connect = render(&Error::Timeout {
            kind: radarr_core::error::TimeoutKind::Connect,
        });
        assert!(!connect.contains("list before retrying"), "{connect}");
    }

    #[test]
    fn a_core_error_renders_no_cause_chain() {
        let cause = std::io::Error::other("root cause: upstream detail SENTINEL");
        assert_eq!(render(&Error::Io(cause)), "I/O error (other error)");
    }

    #[tokio::test]
    async fn a_partial_bulk_delete_names_the_deleted_ids_and_renders_its_cause() {
        let error = Error::PartialBulkDelete {
            deleted_ids: vec![101.try_into().unwrap(), 102.try_into().unwrap()],
            source: Box::new(api_error(500, json!({"message": "boom"}).to_string()).await),
        };
        assert_eq!(
            render(&error),
            "bulk delete failed: API error (500): boom; it had already deleted ids [101, 102]"
        );
    }

    #[tokio::test]
    async fn a_transport_error_names_its_cause_without_the_url() {
        // Port 9 is privileged, so no other test can listen on it.
        let client = reqwest::Client::new();
        let url = "http://127.0.0.1:9/api/v3/system/status?apikey=hunter2";
        let error = Error::from(client.get(url).send().await.unwrap_err());
        let message = render(&error);
        assert_eq!(message, "HTTP transport error: connection refused");
    }

    /// The error of a request to `scheme` on a port that answers with `reply`.
    async fn answered_with(scheme: &str, reply: &'static [u8]) -> Error {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut socket, _peer) = listener.accept().await.unwrap();
            let mut request = [0; 16];
            let _read = socket.read(&mut request).await.unwrap();
            socket.write_all(reply).await.unwrap();
        });
        let client = RadarrClient::builder()
            .base_url(format!("{scheme}://{address}"))
            .api_key(SecretString::from("hunter2"))
            .build()
            .unwrap();
        client.tags().list().await.unwrap_err()
    }

    #[tokio::test]
    async fn a_transport_error_without_a_known_name_shows_what_the_http_library_says() {
        // The two ways to mix up a plain and a TLS port.
        for (scheme, reply, cause) in [
            (
                "https",
                &b"HTTP/1.1 400 Bad Request\r\n\r\n"[..],
                "received corrupt message of type InvalidContentType",
            ),
            (
                "http",
                &b"\x15\x03\x01\x00\x02\x02\x46"[..],
                "invalid HTTP version parsed",
            ),
        ] {
            let message = render(&answered_with(scheme, reply).await);
            assert!(
                message.starts_with(&format!("HTTP transport error: {cause}")),
                "{scheme}: {message}"
            );
            for hidden in ["127.0.0.1", "hunter2"] {
                assert!(!message.contains(hidden), "{scheme}: {message}");
            }
        }
    }

    #[test]
    fn a_redirect_names_the_setting_to_change_but_not_its_target() {
        let message = render(&Error::Redirected {
            location: Some("https://proxy.example/radarr/".to_owned()),
            response: ApiError::new(302, ""),
        });
        assert_eq!(
            message,
            "Radarr redirected the request (HTTP 302); set base_url to the final URL"
        );
    }

    #[test]
    fn a_body_that_does_not_decode_names_the_field_and_the_expectation_but_not_the_value() {
        let Err(source) = serde_json::from_value::<u32>(json!("SENTINEL")) else {
            panic!("a string is not a u32");
        };
        assert_eq!(
            refusal(&Failure::Serialize {
                field: "config",
                source
            }),
            "invalid_arguments: config: invalid type; expected u32"
        );
    }

    #[test]
    fn input_the_client_refuses_reads_like_any_other_argument_error() {
        let error = Error::InvalidInput {
            field: "ids",
            message: "needs at least one id".to_owned(),
        };
        let expected = "invalid_arguments: ids: needs at least one id";
        assert_eq!(render(&error), expected);
        assert_eq!(refusal(&error.into()), expected);
    }
}
