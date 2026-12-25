//! Bounds the serialized size of a whole tool result.

use rmcp::model::CallToolResult;

use super::catalog::Entry;
use super::error::tool_error;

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

/// Starts the text of a successful result replaced for its size.
const TOO_LARGE: &str = "response_too_large";

/// Ends an error text cut to fit.
const CUT: &str = " [cut]";

/// The exact compact JSON size of `value`; `None` when it does not serialize.
pub(super) fn serialized_len(value: &impl serde::Serialize) -> Option<usize> {
    let mut count = ByteCount::default();
    serde_json::to_writer(&mut count, value).ok()?;
    Some(count.bytes())
}

/// Replaces a `result` of tool `entry` larger than `max_bytes` with a tool
/// error that fits, so the agent never mistakes the diagnostic for data.
///
/// The error of a read says how to narrow the call, and the error of a change
/// that the change was applied. An error keeps the start of its text. A limit
/// too small for a message gets a shorter one, then an error without content.
pub(super) fn enforce_response_budget(
    entry: &Entry,
    result: CallToolResult,
    max_bytes: usize,
) -> CallToolResult {
    let Some(size) = serialized_len(&result) else {
        return tool_error("failed to measure tool response".to_owned());
    };
    if size <= max_bytes {
        return result;
    }
    let messages = if result.is_error == Some(true) {
        cut_error(&result, max_bytes).into_iter().collect()
    } else if entry.read_only {
        too_large_read(entry, size, max_bytes)
    } else {
        too_large_change(entry, size, max_bytes)
    };
    messages
        .into_iter()
        .map(tool_error)
        .find(|replacement| serialized_len(replacement).is_some_and(|length| length <= max_bytes))
        .unwrap_or_else(|| CallToolResult::error(Vec::new()))
}

/// What to say, the longest message first, when a read is `size` bytes. It
/// names only the narrowing arguments the tool declares.
fn too_large_read(entry: &Entry, size: usize, max_bytes: usize) -> Vec<String> {
    let declares = |name: &str| entry.declared_keys.iter().any(|key| **key == *name);
    let advice = match (declares("page_size"), declares("verbose")) {
        (true, true) => "; narrow the call with a smaller page_size or verbose: false",
        (true, false) => "; narrow the call with a smaller page_size",
        (false, true) => "; narrow the call with verbose: false",
        (false, false) => "",
    };
    vec![
        format!("{TOO_LARGE}: the result is {size} bytes, over the {max_bytes}-byte limit{advice}"),
        TOO_LARGE.to_owned(),
    ]
}

/// What to say, the longest message first, when the result of an applied
/// change is `size` bytes. Every message says that the change was applied.
fn too_large_change(entry: &Entry, size: usize, max_bytes: usize) -> Vec<String> {
    let check = entry
        .list_tool
        .map_or_default(|tool| format!("; check the change with {tool}"));
    vec![
        format!(
            "{TOO_LARGE}: the change was applied, so do not repeat the call; its result is \
             {size} bytes, over the {max_bytes}-byte limit{check}"
        ),
        format!("{TOO_LARGE}: the change was applied, so do not repeat the call"),
        "applied; do not repeat".to_owned(),
        "applied".to_owned(),
    ]
}

/// The longest start of the error text of `result` that fits `max_bytes`
/// with [`CUT`] after it; `None` when not even the mark fits.
fn cut_error(result: &CallToolResult, max_bytes: usize) -> Option<String> {
    let text = &result.content.first()?.as_text()?.text;
    let marked = serialized_len(&tool_error(CUT.to_owned()))?;
    let mut room = max_bytes.checked_sub(marked)?;
    let kept = text.chars().take_while(|character| {
        let fits = escaped_len(*character).and_then(|length| room.checked_sub(length));
        room = fits.unwrap_or(room);
        fits.is_some()
    });
    Some(kept.chain(CUT.chars()).collect())
}

/// The bytes `character` takes inside a JSON string.
fn escaped_len(character: char) -> Option<usize> {
    serialized_len(&character)?.checked_sub("\"\"".len())
}

#[cfg(test)]
mod tests {
    use std::alloc::System;

    use rmcp::model::{CallToolResult, ContentBlock};
    use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

    use super::{ByteCount, CUT, serialized_len};
    use crate::tools::catalog::Catalog;

    /// The allocator of the whole `radarr-mcp` unit-test binary. Its counters
    /// are process-wide, which is sound because nextest runs every test in its
    /// own process.
    #[global_allocator]
    static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

    fn text(result: &CallToolResult) -> &str {
        &result.content[0].as_text().unwrap().text
    }

    /// Applies a budget of `max_bytes` to a `result` of `tool`.
    fn enforce(tool: &str, result: CallToolResult, max_bytes: usize) -> CallToolResult {
        super::enforce_response_budget(&Catalog::new().entries[tool], result, max_bytes)
    }

    /// The text of `tool`'s 300-byte result under a budget of 299 bytes.
    fn oversized(tool: &str) -> String {
        let result = CallToolResult::structured(serde_json::json!({ "blob": "x".repeat(87) }));
        assert_eq!(serialized_len(&result), Some(300));
        text(&enforce(tool, result, 299)).to_owned()
    }

    #[test]
    fn measuring_the_budget_allocates_nothing() {
        let large =
            || CallToolResult::structured(serde_json::json!({ "blob": "x".repeat(1 << 20) }));
        let result = large();
        let size = serde_json::to_vec(&result).unwrap().len();
        let entry = &Catalog::new().entries["radarr_list_movies"];

        let region = Region::new(GLOBAL);
        let guarded = super::enforce_response_budget(entry, result, size);
        let allocated = region.change().bytes_allocated;
        assert!(guarded.structured_content.is_some(), "an exact fit passes");
        assert_eq!(allocated, 0, "passing a {size}-byte result allocated");

        let oversized = large();
        let replacing = Region::new(GLOBAL);
        let replaced = super::enforce_response_budget(entry, oversized, size - 1);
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
            CallToolResult::structured(serde_json::json!({ "blob": "é\"\n".repeat(4096) })),
            error,
        ] {
            assert_eq!(
                serialized_len(&result).unwrap(),
                serde_json::to_vec(&result).unwrap().len()
            );
        }
    }

    #[test]
    fn an_oversized_read_names_only_the_narrowing_arguments_it_takes() {
        for (tool, advice) in [
            (
                "radarr_list_movies",
                "; narrow the call with a smaller page_size or verbose: false",
            ),
            (
                "radarr_list_logs",
                "; narrow the call with a smaller page_size",
            ),
            (
                "radarr_list_collections",
                "; narrow the call with verbose: false",
            ),
            ("radarr_get_movie", ""),
        ] {
            assert_eq!(
                oversized(tool),
                format!(
                    "response_too_large: the result is 300 bytes, over the 299-byte limit{advice}"
                )
            );
        }
    }

    #[test]
    fn an_oversized_change_says_it_was_applied_and_where_to_check_it() {
        for (tool, check) in [
            (
                "radarr_bulk_edit_movies",
                "; check the change with radarr_list_movies",
            ),
            (
                "radarr_update_tag",
                "; check the change with radarr_list_tags",
            ),
            ("radarr_set_host_config", ""),
        ] {
            assert_eq!(
                oversized(tool),
                format!(
                    "response_too_large: the change was applied, so do not repeat the call; its \
                     result is 300 bytes, over the 299-byte limit{check}"
                )
            );
        }
    }

    #[test]
    fn the_whole_result_is_measured_at_its_exact_boundary() {
        let original = CallToolResult::structured(serde_json::json!({ "blob": "x".repeat(200) }));
        let exact = serde_json::to_vec(&original).unwrap().len();
        assert_eq!(
            enforce("radarr_list_movies", original.clone(), exact),
            original
        );
        let guarded = enforce("radarr_list_movies", original, exact - 1);
        assert!(text(&guarded).starts_with("response_too_large"));
        assert!(guarded.structured_content.is_none());
    }

    /// The replacement of a `result` of `tool` under every limit from the
    /// smallest a result can meet to one byte below its size, checked to be an
    /// error within the limit.
    fn under_every_limit(tool: &str, result: &CallToolResult) -> Vec<CallToolResult> {
        let smallest = serialized_len(&CallToolResult::error(Vec::new())).unwrap();
        assert_eq!(smallest, 53, "the README names the smallest result");
        let entry = &Catalog::new().entries[tool];
        (smallest..serialized_len(result).unwrap())
            .map(|limit| {
                let replaced = super::enforce_response_budget(entry, result.clone(), limit);
                assert!(serialized_len(&replaced).unwrap() <= limit, "{limit}");
                assert_eq!(replaced.is_error, Some(true), "{limit}");
                assert!(replaced.structured_content.is_none(), "{limit}");
                replaced
            })
            .collect()
    }

    /// The texts of `results`, without the ones that have no content.
    fn texts(results: &[CallToolResult]) -> Vec<&str> {
        results
            .iter()
            .filter(|result| !result.content.is_empty())
            .map(text)
            .collect()
    }

    #[test]
    fn a_change_never_reads_as_undone_however_small_the_limit() {
        let original = CallToolResult::structured(serde_json::json!({ "blob": "x".repeat(400) }));
        let results = under_every_limit("radarr_bulk_edit_movies", &original);
        let texts = texts(&results);
        assert_eq!(texts.first(), Some(&"applied"));
        for text in texts {
            assert!(text.contains("applied"), "{text}");
            assert!(!text.contains("narrow"), "{text}");
        }
    }

    #[test]
    fn a_read_says_it_was_too_large_however_small_the_limit() {
        let original = CallToolResult::structured(serde_json::json!({ "blob": "x".repeat(400) }));
        let results = under_every_limit("radarr_list_movies", &original);
        let texts = texts(&results);
        assert_eq!(texts.first(), Some(&"response_too_large"));
        for text in texts {
            assert!(text.starts_with("response_too_large"), "{text}");
        }
    }

    #[test]
    fn an_oversized_error_keeps_as_much_of_its_text_as_fits() {
        let reason = "API error (400): \"é\"\n\u{1}😀".repeat(20);
        let original = CallToolResult::error(vec![ContentBlock::text(reason.clone())]);
        let results = under_every_limit("radarr_bulk_edit_movies", &original);
        let texts = texts(&results);
        assert_eq!(texts.first(), Some(&CUT));
        for pair in texts.windows(2) {
            assert!(pair[0].len() <= pair[1].len(), "{pair:?}");
        }
        for text in texts {
            let kept = text.strip_suffix(CUT).unwrap();
            assert!(reason.starts_with(kept), "{text}");
        }
        let longest = text(results.last().unwrap()).strip_suffix(CUT).unwrap();
        assert!(reason.len() - longest.len() <= 32, "{longest}");
    }

    #[test]
    fn a_limit_no_result_can_meet_gives_the_smallest_error() {
        let original = CallToolResult::success(vec![ContentBlock::text("x".repeat(2048))]);
        for tool in ["radarr_list_movies", "radarr_bulk_edit_movies"] {
            assert_eq!(
                enforce(tool, original.clone(), 16),
                CallToolResult::error(Vec::new())
            );
        }
    }
}
