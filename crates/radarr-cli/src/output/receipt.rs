//! Receipts: what a write that reports an operation instead of resources did.
//!
//! A receipt is read back from its redacted JSON,
//! `{"operation": "delete", "movieIds": [5], "count": 1, "queued": false}`.
//! JSON keeps that key order; table and CSV use the headers `Operation`,
//! `<Noun> ID`, `Count`, `Queued` with one row per id and the count repeated
//! on each row. A receipt keyed by guids (`releaseGuids`) heads its id
//! column `<Noun> GUID`. A receipt with no ids (`blocklist clear`) drops the
//! id column and prints one row.

use std::io::Write;

use serde_json::Value;

use super::cell::Mode;
use super::{OutputFormat, StdoutError, TableWidth, print_csv, print_table};

/// A receipt's fields, read from its JSON.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Receipt<'a> {
    value: &'a Value,
    operation: String,
    /// The id key, such as `movieIds` or `releaseGuids`, and the ids as
    /// text.
    target: Option<(&'a str, Vec<String>)>,
    count: String,
    queued: bool,
}

impl<'a> Receipt<'a> {
    /// Reads the receipt `value` holds.
    pub(crate) fn read(value: &'a Value) -> Self {
        let target = value
            .as_object()
            .into_iter()
            .flatten()
            .find(|(key, _)| id_noun(key).is_some())
            .map(|(key, ids)| {
                let ids = ids.as_array().map_or(&[][..], Vec::as_slice);
                (
                    key.as_str(),
                    ids.iter().map(|id| Mode::Csv.text(Some(id))).collect(),
                )
            });
        Self {
            value,
            operation: Mode::Csv.text(value.get("operation")),
            target,
            count: Mode::Csv.text(value.get("count")),
            queued: value.get("queued").and_then(Value::as_bool) == Some(true),
        }
    }

    /// What to tell the user about a queued receipt, or `None` when the work
    /// is done.
    pub(crate) fn queued_message(&self) -> Option<String> {
        if !self.queued {
            return None;
        }
        let operation = &self.operation;
        Some(match &self.target {
            Some(("commandIds", ids)) if !ids.is_empty() => {
                let first = ids.first().map_or("", String::as_str);
                format!(
                    "{operation} queued as command {}; follow it with `radarr commands get {first}`",
                    ids.join(", ")
                )
            }
            Some(_) | None => {
                format!("{operation} queued; follow it with `radarr commands list`")
            }
        })
    }

    /// Table and CSV headers.
    fn headers(&self) -> Vec<String> {
        let mut headers = vec!["Operation".to_owned()];
        if let Some((key, _)) = &self.target {
            headers.push(id_header(key));
        }
        headers.extend(["Count".to_owned(), "Queued".to_owned()]);
        headers
    }

    /// Table and CSV rows: one per id with the count repeated, or one row
    /// for a receipt with no ids.
    fn rows(&self, mode: Mode) -> Vec<Vec<String>> {
        let queued = mode.flag(self.queued).to_owned();
        let row = |id: Option<&String>| {
            let mut row = vec![self.operation.clone()];
            row.extend(id.cloned());
            row.extend([self.count.clone(), queued.clone()]);
            row
        };
        match &self.target {
            Some((_, ids)) => ids.iter().map(|id| row(Some(id))).collect(),
            None => vec![row(None)],
        }
    }

    /// Writes the receipt in `format`.
    pub(crate) fn print(
        &self,
        w: &mut impl Write,
        format: OutputFormat,
        width: TableWidth,
    ) -> Result<(), StdoutError> {
        let headers = self.headers();
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        match format {
            OutputFormat::Json => self.print_json(w),
            OutputFormat::Csv => print_csv(w, &headers, &self.rows(Mode::Csv)),
            OutputFormat::Table => print_table(w, &headers, &self.rows(Mode::Table), width),
        }
    }

    /// Pretty JSON in contract key order, which a `serde_json` map would
    /// sort.
    fn print_json(&self, w: &mut impl Write) -> Result<(), StdoutError> {
        let mut keys = vec!["operation"];
        keys.extend(self.target.as_ref().map(|(key, _)| *key));
        keys.extend(["count", "queued"]);
        let write = |out: &mut dyn Write| -> std::io::Result<()> {
            writeln!(out, "{{")?;
            let last = keys.len().saturating_sub(1);
            for (index, key) in keys.iter().enumerate() {
                let value = self.value.get(*key).unwrap_or(&Value::Null);
                let value = serde_json::to_string_pretty(value)?.replace('\n', "\n  ");
                let comma = if index == last { "" } else { "," };
                writeln!(out, "  {}: {value}{comma}", serde_json::to_string(key)?)?;
            }
            writeln!(out, "}}")
        };
        write(w).map_err(StdoutError)
    }
}

/// The noun of an id key and the suffix its header takes: `movieFileIds` is
/// `movieFile` and ` ID`, `releaseGuids` is `release` and ` GUID`.
fn id_noun(key: &str) -> Option<(&str, &'static str)> {
    key.strip_suffix("Ids")
        .map(|noun| (noun, " ID"))
        .or_else(|| key.strip_suffix("Guids").map(|noun| (noun, " GUID")))
}

/// `movieFileIds` becomes `Movie File ID`, `releaseGuids` `Release GUID`.
fn id_header(key: &str) -> String {
    let (noun, suffix) = id_noun(key).unwrap_or((key, " ID"));
    let mut header = String::new();
    for (index, character) in noun.char_indices() {
        if index == 0 {
            header.extend(character.to_uppercase());
        } else {
            if character.is_uppercase() {
                header.push(' ');
            }
            header.push(character);
        }
    }
    header.push_str(suffix);
    header
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn printed(value: &Value, format: OutputFormat) -> String {
        let mut out = Vec::new();
        Receipt::read(value)
            .print(&mut out, format, TableWidth::Full)
            .unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn json_keeps_the_contract_key_order() {
        let value = json!({"count": 1, "movieIds": [5], "operation": "delete", "queued": false});
        assert_eq!(
            printed(&value, OutputFormat::Json),
            "{\n  \"operation\": \"delete\",\n  \"movieIds\": [\n    5\n  ],\n  \"count\": 1,\n  \"queued\": false\n}\n"
        );
    }

    #[test]
    fn rows_are_one_per_id_with_the_count_repeated() {
        let value =
            json!({"operation": "bulk-delete", "movieIds": [1, 2], "count": 2, "queued": false});
        let receipt = Receipt::read(&value);
        assert_eq!(
            receipt.headers(),
            ["Operation", "Movie ID", "Count", "Queued"]
        );
        assert_eq!(
            receipt.rows(Mode::Table),
            [
                ["bulk-delete", "1", "2", "No"],
                ["bulk-delete", "2", "2", "No"]
            ]
        );
    }

    #[test]
    fn a_receipt_without_ids_is_one_row() {
        let value = json!({"operation": "clear", "count": 3, "queued": false});
        let receipt = Receipt::read(&value);
        assert_eq!(receipt.headers(), ["Operation", "Count", "Queued"]);
        assert_eq!(
            printed(&value, OutputFormat::Csv),
            "Operation,Count,Queued\nclear,3,false\n"
        );
        assert_eq!(
            printed(&value, OutputFormat::Json),
            "{\n  \"operation\": \"clear\",\n  \"count\": 3,\n  \"queued\": false\n}\n"
        );
    }

    #[test]
    fn an_empty_id_list_has_no_rows() {
        let value =
            json!({"operation": "bulk-delete", "movieIds": [], "count": 0, "queued": false});
        assert_eq!(
            printed(&value, OutputFormat::Csv),
            "Operation,Movie ID,Count,Queued\n"
        );
    }

    #[test]
    fn id_headers_split_the_camel_case_noun() {
        assert_eq!(id_header("movieFileIds"), "Movie File ID");
        assert_eq!(id_header("tagIds"), "Tag ID");
        assert_eq!(id_header("remotePathMappingIds"), "Remote Path Mapping ID");
        assert_eq!(id_header("releaseGuids"), "Release GUID");
    }

    #[test]
    fn a_guid_receipt_has_one_row_per_guid() {
        let value =
            json!({"operation": "grab", "releaseGuids": ["abc"], "count": 1, "queued": false});
        assert_eq!(
            printed(&value, OutputFormat::Csv),
            "Operation,Release GUID,Count,Queued\ngrab,abc,1,false\n"
        );
        assert_eq!(
            printed(&value, OutputFormat::Json),
            "{\n  \"operation\": \"grab\",\n  \"releaseGuids\": [\n    \"abc\"\n  ],\n  \"count\": 1,\n  \"queued\": false\n}\n"
        );
    }

    #[test]
    fn a_queued_command_receipt_names_the_command() {
        let value =
            json!({"operation": "rss-sync", "commandIds": [42], "count": 1, "queued": true});
        assert_eq!(
            Receipt::read(&value).queued_message().as_deref(),
            Some("rss-sync queued as command 42; follow it with `radarr commands get 42`")
        );
        assert_eq!(
            printed(&value, OutputFormat::Table).lines().nth(3),
            Some("| rss-sync  | 42         | 1     | Yes    |")
        );
    }

    #[test]
    fn a_queued_receipt_without_a_command_id_points_at_the_command_list() {
        for value in [
            json!({"operation": "commit", "count": 1, "queued": true}),
            json!({"operation": "refresh", "commandIds": [], "count": 0, "queued": true}),
            json!({"operation": "refresh", "movieIds": [3], "count": 1, "queued": true}),
        ] {
            let message = Receipt::read(&value).queued_message().unwrap();
            assert!(
                message.ends_with("queued; follow it with `radarr commands list`"),
                "{message}"
            );
        }
    }

    #[test]
    fn a_finished_receipt_has_no_queued_message() {
        let value = json!({"operation": "clear", "count": 1, "queued": false});
        assert_eq!(Receipt::read(&value).queued_message(), None);
    }
}
