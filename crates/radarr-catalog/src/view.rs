//! Table and CSV views: how the CLI projects an operation's output.
//!
//! A view is data, never a renderer, and it only ever reads the output's
//! JSON, never the typed result.

use serde_json::Value;

/// How the CLI shows an operation's output as a table or CSV.
#[derive(Clone, Copy, Debug)]
pub enum View {
    /// One row per item of an array, or one row for any other value.
    Columns {
        /// Columns in output order.
        columns: &'static [Column],
    },
    /// A command Radarr queued to run later, as one row: the CLI then exits
    /// with status 4, and the MCP server says how to follow the command.
    Queued {
        /// Columns in output order.
        columns: &'static [Column],
    },
    /// One row per record of a [`Listing`](crate::Listing), whether it is a
    /// plain array or a page object.
    Page {
        /// Columns in output order.
        columns: &'static [Column],
    },
    /// One row per item of the array under `key` of an object, such as the
    /// `validationFailures` of a provider test.
    Nested {
        /// Wire key of the array.
        key: &'static str,
        /// Columns in output order.
        columns: &'static [Column],
    },
    /// A card of labelled fields for one object; CSV is one row with the
    /// wire keys as headers.
    Fields {
        /// Wire keys and labels, in output order.
        fields: &'static [(&'static str, &'static str)],
    },
    /// A card of every top-level field of one object, sorted by wire key, for
    /// settings whose fields are all worth showing; CSV is one row with the
    /// wire keys as headers.
    AllFields,
    /// A [`Receipt`](crate::Receipt): one row per targeted id.
    Receipt,
    /// The text under `key` of one object, written as is in place of a
    /// table; there is no CSV form.
    Text {
        /// Wire key of the text.
        key: &'static str,
    },
    /// Output with no tabular form; only JSON output is accepted.
    JsonOnly,
}

/// One table column: the wire key it reads and its label.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    key: &'static str,
    label: &'static str,
    cell: Cell,
}

/// How a column turns the value under its key into a cell.
#[derive(Clone, Copy, Debug)]
enum Cell {
    /// The scalar as text; an array or object as compact JSON.
    Value,
    /// Each array item as a value cell, joined with the separator.
    List(&'static str),
    /// The string under a nested key, such as a quality's name.
    Path(&'static [&'static str]),
}

impl Column {
    /// Creates a column showing the value under `key`.
    #[must_use]
    pub const fn new(key: &'static str, label: &'static str) -> Self {
        Self {
            key,
            label,
            cell: Cell::Value,
        }
    }

    /// Creates a column joining the array under `key` with `separator`.
    #[must_use]
    pub const fn list(key: &'static str, label: &'static str, separator: &'static str) -> Self {
        Self {
            key,
            label,
            cell: Cell::List(separator),
        }
    }

    /// Creates a column showing the value found by following `path` below
    /// `key`.
    #[must_use]
    pub const fn path(
        key: &'static str,
        label: &'static str,
        path: &'static [&'static str],
    ) -> Self {
        Self {
            key,
            label,
            cell: Cell::Path(path),
        }
    }

    /// Returns the wire key the column reads.
    #[must_use]
    pub const fn key(&self) -> &'static str {
        self.key
    }

    /// Returns the column label.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        self.label
    }

    /// Renders the cell this column shows for `item`.
    #[must_use]
    pub fn cell(&self, item: &Value) -> String {
        let value = item.get(self.key);
        match self.cell {
            Cell::Value => value_cell(value),
            Cell::List(separator) => match value {
                Some(Value::Array(items)) => items
                    .iter()
                    .map(|element| value_cell(Some(element)))
                    .collect::<Vec<_>>()
                    .join(separator),
                other => value_cell(other),
            },
            Cell::Path(path) => value_cell(
                value.and_then(|value| path.iter().try_fold(value, |value, key| value.get(key))),
            ),
        }
    }
}

/// Renders a value as one cell: a scalar as text, an array or object as
/// compact JSON, and a missing or null value as empty.
#[must_use]
pub fn value_cell(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(value)) => value.clone(),
        Some(Value::Bool(value)) => value.to_string(),
        Some(Value::Number(value)) => value.to_string(),
        Some(value @ (Value::Array(_) | Value::Object(_))) => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Column, value_cell};

    #[test]
    fn value_cells_show_scalars_as_text_and_missing_values_as_empty() {
        assert_eq!(value_cell(None), "");
        assert_eq!(value_cell(Some(&json!(null))), "");
        assert_eq!(value_cell(Some(&json!("a"))), "a");
        assert_eq!(value_cell(Some(&json!(true))), "true");
        assert_eq!(value_cell(Some(&json!(7))), "7");
        assert_eq!(value_cell(Some(&json!([1, 2]))), "[1,2]");
    }

    #[test]
    fn a_list_column_joins_array_items() {
        let column = Column::list("tags", "Tags", ", ");
        assert_eq!(column.cell(&json!({ "tags": [1, 2] })), "1, 2");
        assert_eq!(column.cell(&json!({ "tags": "x" })), "x");
        assert_eq!(column.label(), "Tags");
        assert_eq!(column.key(), "tags");
    }

    #[test]
    fn a_path_column_follows_nested_keys() {
        let column = Column::path("quality", "Quality", &["quality", "name"]);
        let item = json!({ "quality": { "quality": { "name": "Bluray-1080p" } } });
        assert_eq!(column.cell(&item), "Bluray-1080p");
        assert_eq!(column.cell(&json!({ "quality": {} })), "");
        assert_eq!(column.cell(&json!({})), "");
    }
}
