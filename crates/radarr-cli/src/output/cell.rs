//! JSON values as cell and card text: never JSON, `Yes`/`No` in tables.

use radarr_catalog::Column;
use serde_json::Value;

/// Which format a cell is written for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// A table: booleans read `Yes`/`No`.
    Table,
    /// CSV: booleans stay `true`/`false` for scripts.
    Csv,
}

impl Mode {
    /// A boolean as this mode shows it.
    pub(crate) const fn flag(self, value: bool) -> &'static str {
        match (self, value) {
            (Self::Table, true) => "Yes",
            (Self::Table, false) => "No",
            (Self::Csv, true) => "true",
            (Self::Csv, false) => "false",
        }
    }

    /// The cell `column` shows for `item`: the column's own text, with a
    /// boolean shown as this mode shows it.
    pub(crate) fn column(self, column: &Column, item: &Value) -> String {
        match item.get(column.key()) {
            Some(Value::Bool(value)) => self.flag(*value).to_owned(),
            Some(_) | None => column.cell(item),
        }
    }

    /// A JSON value as card or cell text, never as JSON: a string unquoted,
    /// a boolean as [`Mode::flag`] shows it, null or missing empty, array
    /// items joined with `, ` and object entries as `key: value`.
    pub(crate) fn text(self, value: Option<&Value>) -> String {
        match value {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(text)) => text.clone(),
            Some(Value::Bool(value)) => self.flag(*value).to_owned(),
            Some(Value::Number(number)) => number.to_string(),
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| self.text(Some(item)))
                .collect::<Vec<_>>()
                .join(", "),
            Some(Value::Object(entries)) => entries
                .iter()
                .map(|(key, item)| format!("{key}: {}", self.text(Some(item))))
                .collect::<Vec<_>>()
                .join(", "),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn text_never_prints_json() {
        assert_eq!(Mode::Table.text(None), "");
        assert_eq!(Mode::Table.text(Some(&json!(null))), "");
        assert_eq!(Mode::Table.text(Some(&json!("a \"b\""))), "a \"b\"");
        assert_eq!(Mode::Table.text(Some(&json!(true))), "Yes");
        assert_eq!(Mode::Csv.text(Some(&json!(false))), "false");
        assert_eq!(Mode::Table.text(Some(&json!(2.5))), "2.5");
        assert_eq!(Mode::Table.text(Some(&json!([2000, 2010]))), "2000, 2010");
        assert_eq!(
            Mode::Table.text(Some(&json!({"min": 1, "on": [true, null]}))),
            "min: 1, on: Yes, "
        );
    }

    #[test]
    fn flags_read_yes_no_in_tables_and_true_false_in_csv() {
        assert_eq!(Mode::Table.flag(true), "Yes");
        assert_eq!(Mode::Table.flag(false), "No");
        assert_eq!(Mode::Csv.flag(true), "true");
        assert_eq!(Mode::Csv.flag(false), "false");
    }

    #[test]
    fn a_boolean_column_follows_the_mode_and_others_the_column() {
        let monitored = Column::new("monitored", "Monitored");
        let tags = Column::list("tags", "Tags", ", ");
        let item = json!({"monitored": false, "tags": [1, 2]});
        assert_eq!(Mode::Table.column(&monitored, &item), "No");
        assert_eq!(Mode::Csv.column(&monitored, &item), "false");
        assert_eq!(Mode::Table.column(&tags, &item), "1, 2");
    }
}
