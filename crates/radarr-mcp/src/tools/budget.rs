//! Bounds the serialized size of a whole tool result.

use rmcp::model::{CallToolResult, ContentBlock};

/// A writer that only counts the bytes written to it, so measuring a value
/// never builds a second serialization.
#[derive(Debug, Default)]
pub(super) struct ByteCount(usize);

impl ByteCount {
    /// The bytes counted so far.
    pub(super) const fn bytes(&self) -> usize {
        self.0
    }
}

impl std::io::Write for ByteCount {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.saturating_add(buf.len());
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The text of a too-large result when the limit cannot hold even the
/// diagnostic.
const TOO_LARGE: &str = "response_too_large";

/// The exact compact JSON size of `value`; `None` when it does not serialize.
pub(super) fn serialized_len(value: &impl serde::Serialize) -> Option<usize> {
    let mut count = ByteCount::default();
    serde_json::to_writer(&mut count, value).ok()?;
    Some(count.bytes())
}

/// Replaces a tool result larger than `max_bytes` with a tool error telling
/// the agent how to narrow the call. A replaced success becomes an error too,
/// so the agent never mistakes the diagnostic for data.
pub(super) fn enforce_response_budget(result: CallToolResult, max_bytes: usize) -> CallToolResult {
    let Some(size) = serialized_len(&result) else {
        return CallToolResult::error(vec![ContentBlock::text("failed to measure tool response")]);
    };
    if size <= max_bytes {
        return result;
    }
    let message = format!(
        "{TOO_LARGE}: the result is {size} bytes, over the {max_bytes}-byte limit; \
         narrow the call with a smaller page_size, a filter, or verbose: false"
    );
    let replacement = CallToolResult::error(vec![ContentBlock::text(message)]);
    if serialized_len(&replacement).is_some_and(|replacement_size| replacement_size <= max_bytes) {
        replacement
    } else {
        CallToolResult::error(vec![ContentBlock::text(TOO_LARGE)])
    }
}

#[cfg(test)]
mod tests {
    use std::alloc::System;

    use radarr_core::{Redacted, Secrets};
    use rmcp::model::{CallToolResult, ContentBlock};
    use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

    use super::{ByteCount, enforce_response_budget, serialized_len};
    use crate::tools::json::Json;

    /// The allocator of the whole `radarr-mcp` unit-test binary. Its counters
    /// are process-wide, which is sound because nextest runs every test in its
    /// own process.
    #[global_allocator]
    static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

    fn structured(value: &serde_json::Value) -> CallToolResult {
        Json(Redacted::new(value, &Secrets::default()).unwrap()).into_result()
    }

    fn text(result: &CallToolResult) -> &str {
        &result.content[0].as_text().unwrap().text
    }

    #[test]
    fn measuring_the_budget_allocates_nothing() {
        let large = || structured(&serde_json::json!({ "blob": "x".repeat(1 << 20) }));
        let result = large();
        let size = serde_json::to_vec(&result).unwrap().len();

        let region = Region::new(GLOBAL);
        let guarded = enforce_response_budget(result, size);
        let allocated = region.change().bytes_allocated;
        assert!(guarded.structured_content.is_some(), "an exact fit passes");
        assert_eq!(allocated, 0, "passing a {size}-byte result allocated");

        let oversized = large();
        let replacing = Region::new(GLOBAL);
        let replaced = enforce_response_budget(oversized, size - 1);
        let replacing_allocated = replacing.change().bytes_allocated;
        assert!(text(&replaced).starts_with("response_too_large"));
        assert!(
            replacing_allocated < 1024,
            "replacing a {size}-byte result allocated {replacing_allocated} bytes"
        );
    }

    #[test]
    fn the_count_is_the_exact_serialized_size() {
        assert_eq!(size_of::<ByteCount>(), size_of::<usize>());
        let mut error = CallToolResult::success(vec![ContentBlock::text("x".repeat(512))]);
        error.is_error = Some(true);
        for result in [
            CallToolResult::success(vec![ContentBlock::text("{\"ok\":true}")]),
            structured(&serde_json::json!({ "blob": "é\"\n".repeat(4096) })),
            error,
        ] {
            assert_eq!(
                serialized_len(&result).unwrap(),
                serde_json::to_vec(&result).unwrap().len()
            );
        }
    }

    #[test]
    fn a_70_kib_success_becomes_a_response_too_large_error() {
        let original = structured(&serde_json::json!({ "blob": "x".repeat(70 * 1024) }));
        let guarded = enforce_response_budget(original, 65_536);
        assert_eq!(guarded.is_error, Some(true));
        assert!(guarded.structured_content.is_none());
        let message = text(&guarded);
        assert!(
            message.starts_with("response_too_large: the result is "),
            "{message}"
        );
        assert!(message.contains("over the 65536-byte limit"), "{message}");
        for narrowing in ["page_size", "a filter", "verbose: false"] {
            assert!(message.contains(narrowing), "{message}");
        }
    }

    #[test]
    fn the_whole_result_is_measured_at_its_exact_boundary() {
        let original = structured(&serde_json::json!({ "blob": "x".repeat(200) }));
        let exact = serde_json::to_vec(&original).unwrap().len();
        assert_eq!(enforce_response_budget(original.clone(), exact), original);
        let guarded = enforce_response_budget(original, exact - 1);
        assert!(text(&guarded).starts_with("response_too_large"));
    }

    #[test]
    fn an_oversize_error_stays_an_error() {
        let mut original = CallToolResult::success(vec![ContentBlock::text("x".repeat(2048))]);
        original.is_error = Some(true);
        let guarded = enforce_response_budget(original, 256);
        assert_eq!(guarded.is_error, Some(true));
        assert!(text(&guarded).starts_with("response_too_large"));
        assert!(serde_json::to_vec(&guarded).unwrap().len() <= 256);
    }

    #[test]
    fn a_limit_too_small_for_the_diagnostic_gives_a_fixed_error() {
        let original = CallToolResult::success(vec![ContentBlock::text("x".repeat(2048))]);
        let guarded = enforce_response_budget(original, 16);
        assert_eq!(guarded.is_error, Some(true));
        assert_eq!(
            guarded.content,
            vec![ContentBlock::text("response_too_large")]
        );
    }
}
