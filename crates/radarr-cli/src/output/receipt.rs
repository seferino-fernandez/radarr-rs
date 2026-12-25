//! Receipts: what a write that reports an operation instead of resources did.
//!
//! A receipt is read back from its JSON,
//! `{"operation": "delete", "movieIds": [5], "count": 1}`.
//! JSON is printed as is; table and CSV use the headers `Operation`,
//! `<Noun> ID` and `Count` with one row per id and the count repeated on each
//! row. A receipt with no ids (`blocklist clear`) drops the id column and
//! prints one row.

use std::io::Write;

use serde_json::Value;

use super::cell::Mode;
use super::{OutputFormat, StdoutError, TableWidth, print_csv, print_json, print_table};

/// A receipt's fields, read from its JSON.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Receipt<'a> {
    value: &'a Value,
    operation: String,
    /// The id key, such as `movieIds`, and the ids as text.
    target: Option<(&'a str, Vec<String>)>,
    count: String,
}

impl<'a> Receipt<'a> {
    /// Reads the receipt `value` holds.
    pub(crate) fn read(value: &'a Value) -> Self {
        let target = value
            .as_object()
            .into_iter()
            .flatten()
            .find(|(key, _)| key.ends_with("Ids"))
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
        }
    }

    /// Table and CSV headers.
    fn headers(&self) -> Vec<String> {
        let mut headers = vec!["Operation".to_owned()];
        if let Some((key, _)) = &self.target {
            headers.push(id_header(key));
        }
        headers.push("Count".to_owned());
        headers
    }

    /// Table and CSV rows: one per id with the count repeated, or one row
    /// for a receipt with no ids.
    fn rows(&self) -> Vec<Vec<String>> {
        let row = |id: Option<&String>| {
            let mut row = vec![self.operation.clone()];
            row.extend(id.cloned());
            row.push(self.count.clone());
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
            OutputFormat::Json => print_json(w, self.value),
            OutputFormat::Csv => print_csv(w, &headers, &self.rows()),
            OutputFormat::Table => print_table(w, &headers, &self.rows(), width),
        }
    }
}

/// `movieFileIds` becomes `Movie File ID`.
fn id_header(key: &str) -> String {
    let noun = key.strip_suffix("Ids").unwrap_or(key);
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
    header.push_str(" ID");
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
        let receipt = radarr_catalog::Receipt::ids("delete", "movieIds", [5]);
        let value = serde_json::to_value(receipt).unwrap();
        assert_eq!(
            printed(&value, OutputFormat::Json),
            "{\n  \"operation\": \"delete\",\n  \"movieIds\": [\n    5\n  ],\n  \"count\": 1\n}\n"
        );
    }

    #[test]
    fn rows_are_one_per_id_with_the_count_repeated() {
        let value = json!({"operation": "bulk-delete", "movieIds": [1, 2], "count": 2});
        let receipt = Receipt::read(&value);
        assert_eq!(receipt.headers(), ["Operation", "Movie ID", "Count"]);
        assert_eq!(
            receipt.rows(),
            [["bulk-delete", "1", "2"], ["bulk-delete", "2", "2"]]
        );
    }

    #[test]
    fn a_receipt_without_ids_is_one_row() {
        let value = json!({"operation": "clear", "count": 3});
        let receipt = Receipt::read(&value);
        assert_eq!(receipt.headers(), ["Operation", "Count"]);
        assert_eq!(
            printed(&value, OutputFormat::Csv),
            "Operation,Count\nclear,3\n"
        );
        assert_eq!(
            printed(&value, OutputFormat::Json),
            "{\n  \"operation\": \"clear\",\n  \"count\": 3\n}\n"
        );
    }

    #[test]
    fn an_empty_id_list_has_no_rows() {
        let value = json!({"operation": "bulk-delete", "movieIds": [], "count": 0});
        assert_eq!(
            printed(&value, OutputFormat::Csv),
            "Operation,Movie ID,Count\n"
        );
    }

    #[test]
    fn id_headers_split_the_camel_case_noun() {
        assert_eq!(id_header("movieFileIds"), "Movie File ID");
        assert_eq!(id_header("tagIds"), "Tag ID");
        assert_eq!(id_header("remotePathMappingIds"), "Remote Path Mapping ID");
    }
}
