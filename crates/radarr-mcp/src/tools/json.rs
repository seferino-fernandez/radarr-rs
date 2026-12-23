//! [`Json`]: the structured output every tool returns, built in one pass.
//!
//! It replaces rmcp's `Json` wrapper, which `clippy.toml` bans. The value is
//! already redacted, so it moves into `structured_content` without a copy and
//! its text block is serialized once from it.

use radarr_core::Redacted;
use rmcp::model::CallToolResult;

/// A tool's structured output: a redacted `T` as `structured_content`,
/// mirrored once as JSON text.
pub(crate) struct Json<T>(pub(crate) Redacted<T>);

impl<T> Json<T> {
    /// The successful tool result carrying the redacted value.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one place a structured result is built, always from an already redacted value"
    )]
    pub(crate) fn into_result(self) -> CallToolResult {
        CallToolResult::structured(self.0.into_value())
    }
}

#[cfg(test)]
mod tests {
    use radarr_core::{Redacted, Secrets};
    use serde_json::{Value, json};

    use super::Json;

    /// The address of the heap buffer of the string under `key`.
    fn buffer(value: &Value, key: &str) -> *const u8 {
        value[key].as_str().unwrap().as_ptr()
    }

    #[test]
    fn the_redacted_value_moves_into_structured_content_and_its_text_is_serialized_once() {
        let redacted = Redacted::new(
            &json!({"blob": "x".repeat(4096), "apiKey": "sentinel-secret"}),
            &Secrets::default(),
        )
        .unwrap();
        let before = buffer(redacted.as_value(), "blob");

        let result = Json(redacted).into_result();

        let structured = result.structured_content.as_ref().unwrap();
        assert_eq!(buffer(structured, "blob"), before, "the value was copied");
        assert_eq!(structured["apiKey"], "********");
        assert_eq!(result.content.len(), 1);
        let text = &result.content[0].as_text().unwrap().text;
        assert_eq!(text, &serde_json::to_string(structured).unwrap());
        assert!(!text.contains("sentinel-secret"));
        assert_eq!(result.is_error, Some(false));
    }
}
