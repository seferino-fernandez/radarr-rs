//! [`ToolError`]: a failed tool call rendered for the model. It carries the
//! core error's public message and a next step, never a cause chain, serde
//! text or a raw response body.

use std::fmt;

use radarr_catalog::Failure;
use radarr_core::{ApiError, Error, Redacted, Secrets};
use rmcp::model::{CallToolResult, ContentBlock, IntoContents};
use serde_json::Value;

use super::arguments::reason;

/// Starts the text of a not-found error, so the call pipeline can name the
/// list tool that finds valid ids.
pub(super) const NOT_FOUND: &str = "not_found: ";

/// The most of an upstream validation message a tool error carries.
const MAX_UPSTREAM_MESSAGE_BYTES: usize = 1024;

/// A rendered, redacted tool-call error.
#[derive(Debug)]
pub(crate) struct ToolError(String);

impl ToolError {
    /// The tool error for a core `error`, masking the configured API key in
    /// `secrets` wherever the text carries it.
    pub(crate) fn new(error: &Error, secrets: &Secrets) -> Self {
        Self(render(error, secrets))
    }

    /// The tool error for a failed operation. A body that does not decode is
    /// an argument error: it names what serde expected, never the submitted
    /// value.
    pub(crate) fn from_failure(failure: &Failure, secrets: &Secrets) -> Self {
        match failure {
            Failure::Core(error) => Self::new(error, secrets),
            Failure::Serialize(error) => {
                Self(format!("invalid_arguments: {failure}: {}", reason(error)))
            }
        }
    }

    /// The tool error result carrying this message.
    pub(crate) fn into_result(self) -> CallToolResult {
        CallToolResult::error(vec![ContentBlock::text(self.0)])
    }
}

impl From<String> for ToolError {
    fn from(message: String) -> Self {
        Self(message)
    }
}

impl fmt::Display for ToolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl IntoContents for ToolError {
    fn into_contents(self) -> Vec<ContentBlock> {
        vec![ContentBlock::text(self.0)]
    }
}

fn render(error: &Error, secrets: &Secrets) -> String {
    if let Error::PartialBulkDelete {
        deleted_ids,
        source,
    } = error
    {
        return format!(
            "bulk delete failed after deleting ids {deleted_ids:?}: {}",
            render(source, secrets)
        );
    }
    let message = if let Error::Api(api) = error {
        api_message(api, secrets)
    } else {
        Redacted::redact_text(&error.public_message(), secrets).into_owned()
    };
    if error.is_not_found() {
        format!("{NOT_FOUND}{message}")
    } else if error.outcome_unknown() {
        format!("{message}; the request may have reached Radarr, so list before retrying")
    } else {
        message
    }
}

/// `API error (<status>)` and Radarr's own validation message, capped and
/// redacted. The rest of the body is left out: it can echo submitted values.
fn api_message(api: &ApiError, secrets: &Secrets) -> String {
    let status = api.status();
    match upstream_message(api.message()) {
        Some(message) => {
            let message = Redacted::redact_text(cap(&message), secrets);
            format!("API error ({status}): {message}")
        }
        None => format!("API error ({status})"),
    }
}

/// The message in a JSON error body: its `message`, `detail` or `error`
/// (text, or an object's `message`), or each `propertyName: errorMessage` of a
/// validation-failure array.
fn upstream_message(body: &str) -> Option<String> {
    let parsed: Value = serde_json::from_str(body).ok()?;
    if let Value::Array(failures) = &parsed {
        let messages: Vec<String> = failures
            .iter()
            .filter_map(|failure| {
                let message = failure.get("errorMessage")?.as_str()?;
                Some(match failure.get("propertyName").and_then(Value::as_str) {
                    Some(property) => format!("{property}: {message}"),
                    None => message.to_owned(),
                })
            })
            .collect();
        return (!messages.is_empty()).then(|| messages.join("; "));
    }
    ["message", "detail", "error"]
        .into_iter()
        .filter_map(|key| parsed.get(key))
        .find_map(|value| {
            value
                .as_str()
                .or_else(|| value.get("message").and_then(Value::as_str))
        })
        .map(str::to_owned)
}

/// The longest prefix of `message` within the cap that ends on a character
/// boundary.
fn cap(message: &str) -> &str {
    if message.len() <= MAX_UPSTREAM_MESSAGE_BYTES {
        return message;
    }
    let end = (0..=MAX_UPSTREAM_MESSAGE_BYTES)
        .rev()
        .find(|index| message.is_char_boundary(*index))
        .unwrap_or_default();
    message.get(..end).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use radarr_core::testing::Canned;
    use radarr_core::{Error, Method, SecretString, Secrets};
    use rmcp::handler::server::tool::IntoCallToolResult;
    use rmcp::model::{CallToolResponse, CallToolResult, ContentBlock, IntoContents};
    use serde_json::json;

    use crate::tools::test_support::{KEY, Radarr};

    use super::ToolError;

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

    fn secrets() -> Secrets {
        Secrets::new(SecretString::from(KEY))
    }

    fn rendered(error: &Error) -> String {
        ToolError::new(error, &secrets()).to_string()
    }

    #[tokio::test]
    async fn an_api_400_surfaces_its_message_but_never_the_raw_body() {
        let body = json!({
            "message": "Path is not valid",
            "attemptedValue": "SENTINEL-VALUE",
            "stack": "at Radarr.Api SENTINEL-STACK",
        });
        let message = rendered(&api_error(400, body.to_string()).await);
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
            assert_eq!(rendered(&api_error(422, body.to_string()).await), expected);
        }
    }

    #[tokio::test]
    async fn a_validation_array_surfaces_each_message_without_attempted_values() {
        let body = json!([
            {"propertyName": "Path", "errorMessage": "Invalid path", "attemptedValue": "SENTINEL"},
            {"propertyName": "RootFolderPath", "errorMessage": "Does not exist"},
        ]);
        assert_eq!(
            rendered(&api_error(400, body.to_string()).await),
            "API error (400): Path: Invalid path; RootFolderPath: Does not exist"
        );
    }

    #[tokio::test]
    async fn a_body_without_a_message_is_left_out() {
        assert_eq!(
            rendered(&api_error(500, "boom SENTINEL").await),
            "API error (500)"
        );
        assert_eq!(rendered(&api_error(500, "").await), "API error (500)");
    }

    #[tokio::test]
    async fn the_upstream_message_is_capped_at_one_kibibyte_and_redacted() {
        let long = json!({"message": format!("{}é{}", "x".repeat(1023), "y".repeat(100))});
        let message = rendered(&api_error(400, long.to_string()).await);
        assert_eq!(message, format!("API error (400): {}", "x".repeat(1023)));

        let secret = json!({"message": "failed http://host/x?apikey=hunter2"});
        let masked = rendered(&api_error(500, secret.to_string()).await);
        assert_eq!(
            masked,
            "API error (500): failed http://host/x?apikey=********"
        );
    }

    #[test]
    fn the_configured_api_key_is_masked_in_every_message() {
        let error = Error::InvalidInput {
            field: "name",
            message: format!("no tag named {KEY}"),
        };
        let message = rendered(&error);
        assert!(!message.contains(KEY), "{message}");
        assert!(message.contains("no tag named ********"), "{message}");
    }

    #[tokio::test]
    async fn not_found_is_marked_for_the_list_tool_hint() {
        let typed = rendered(&Error::NotFound {
            kind: "Tag",
            id: "5".into(),
        });
        assert_eq!(typed, "not_found: Tag 5 not found.");
        let api = rendered(&api_error(404, "").await);
        assert_eq!(api, "not_found: API error (404)");
    }

    #[test]
    fn an_unknown_outcome_says_to_list_before_retrying() {
        let message = rendered(&Error::Timeout {
            kind: radarr_core::error::TimeoutKind::Request,
        });
        assert!(
            message.ends_with("; the request may have reached Radarr, so list before retrying"),
            "{message}"
        );
        let connect = rendered(&Error::Timeout {
            kind: radarr_core::error::TimeoutKind::Connect,
        });
        assert!(!connect.contains("list before retrying"), "{connect}");
    }

    #[test]
    fn a_core_error_renders_no_cause_chain() {
        let cause = std::io::Error::other("root cause: upstream detail SENTINEL");
        assert_eq!(rendered(&Error::Io(cause)), "I/O error (other error)");
    }

    #[tokio::test]
    async fn a_partial_bulk_delete_names_the_deleted_ids_and_renders_its_cause() {
        let error = Error::PartialBulkDelete {
            deleted_ids: vec![101, 102],
            source: Box::new(api_error(500, json!({"message": "boom"}).to_string()).await),
        };
        assert_eq!(
            rendered(&error),
            "bulk delete failed after deleting ids [101, 102]: API error (500): boom"
        );
    }

    /// A local port nothing listens on: bound, read, then released.
    fn closed_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .unwrap()
            .port()
    }

    #[tokio::test]
    async fn a_transport_error_names_its_cause_without_the_url() {
        let client = reqwest::Client::new();
        let url = format!(
            "http://127.0.0.1:{}/api/v3/system/status?apikey=hunter2",
            closed_port()
        );
        let error = Error::from(client.get(url).send().await.unwrap_err());
        let message = rendered(&error);
        assert_eq!(message, "HTTP transport error: connection refused");
    }

    #[test]
    fn a_redirect_is_a_tool_error_not_a_protocol_error() {
        let error = Error::Redirected {
            status: 302,
            location: Some("https://proxy.example/radarr/".to_owned()),
        };
        let result: Result<CallToolResult, ToolError> = Err(ToolError::new(&error, &secrets()));
        let Ok(CallToolResponse::Complete(result)) = result.into_call_tool_result() else {
            panic!("a redirect must complete as a tool result");
        };
        assert_eq!(result.is_error, Some(true));
        assert_eq!(
            result.content,
            vec![ContentBlock::text(
                "Radarr redirected the request (HTTP 302); set base_url to the final URL"
            )]
        );
    }

    #[test]
    fn a_body_that_does_not_decode_names_the_expectation_but_not_the_value() {
        let Err(cause) = serde_json::from_value::<u32>(json!("SENTINEL")) else {
            panic!("a string is not a u32");
        };
        let message =
            ToolError::from_failure(&radarr_catalog::Failure::from(cause), &secrets()).to_string();
        assert_eq!(
            message,
            "invalid_arguments: the JSON body does not have the expected shape: \
             invalid type; expected u32"
        );
        let core = radarr_catalog::Failure::from(Error::NotFound {
            kind: "Tag",
            id: "5".into(),
        });
        assert_eq!(
            ToolError::from_failure(&core, &secrets()).to_string(),
            "not_found: Tag 5 not found."
        );
    }

    #[test]
    fn a_tool_error_result_is_one_flagged_text_block() {
        let result = ToolError::from("boom".to_owned()).into_result();
        assert_eq!(result.is_error, Some(true));
        assert_eq!(result.content, vec![ContentBlock::text("boom")]);
    }

    #[test]
    fn a_string_error_is_one_text_block() {
        let message = "invalid input: keep this message unchanged";
        assert_eq!(
            ToolError::from(message.to_owned()).into_contents(),
            vec![ContentBlock::text(message)]
        );
    }
}
