//! Writes a result as its catalogue view says: rows of columns, a
//! card of fields, a receipt, plain text, or JSON.

use std::io::Write;

use radarr_catalog::{Column, View};
use serde_json::Value;

use super::cell::Mode;
use super::receipt::Receipt;
use super::{
    OutputFormat, StdoutError, TableWidth, paging_footer, print_csv, print_json, print_line,
    print_raw, print_table,
};

/// What a table with no rows prints instead.
const EMPTY: &str = "No results.";

/// Writes `value` as `view` shows it in `format`. JSON is the value itself;
/// a view with no tabular form is JSON in every format, and a text view
/// prints its text as is in any other.
pub(crate) fn write(
    w: &mut impl Write,
    format: OutputFormat,
    width: TableWidth,
    view: &View,
    value: &Value,
) -> Result<(), StdoutError> {
    match (view, format) {
        (View::Receipt, _) => Receipt::read(value).print(w, format, width),
        (View::JsonOnly, _) | (_, OutputFormat::Json) => print_json(w, value),
        (View::Text { key }, _) => print_raw(
            w,
            value.get(*key).and_then(Value::as_str).unwrap_or_default(),
        ),
        (View::Columns { columns }, _) => {
            let items = match value {
                Value::Array(items) => items.as_slice(),
                other @ (Value::Null
                | Value::Bool(_)
                | Value::Number(_)
                | Value::String(_)
                | Value::Object(_)) => std::slice::from_ref(other),
            };
            write_rows(w, format, width, columns, items)
        }
        (View::Page { columns }, _) => {
            let records = records(value);
            write_rows(w, format, width, columns, records)?;
            match (format, footer(value)) {
                (OutputFormat::Table, Some(footer)) => print_line(w, &footer),
                _ => Ok(()),
            }
        }
        (View::Nested { key, columns }, _) => {
            write_rows(w, format, width, columns, array(value.get(*key)))
        }
        (View::Fields { fields }, _) => write_card(
            w,
            format,
            width,
            fields
                .iter()
                .map(|(key, label)| (*key, *label, value.get(*key))),
        ),
        (View::AllFields, _) => {
            let mut fields: Vec<_> = value.as_object().into_iter().flatten().collect();
            fields.sort_unstable_by_key(|(key, _)| key.as_str());
            write_card(
                w,
                format,
                width,
                fields
                    .into_iter()
                    .map(|(key, field)| (key.as_str(), key.as_str(), Some(field))),
            )
        }
    }
}

/// One row per item: column labels head a table, wire keys head CSV.
fn write_rows(
    w: &mut impl Write,
    format: OutputFormat,
    width: TableWidth,
    columns: &[Column],
    items: &[Value],
) -> Result<(), StdoutError> {
    let mode = match format {
        OutputFormat::Csv => Mode::Csv,
        OutputFormat::Table | OutputFormat::Json => Mode::Table,
    };
    let rows: Vec<Vec<String>> = items
        .iter()
        .map(|item| {
            columns
                .iter()
                .map(|column| mode.column(column, item))
                .collect()
        })
        .collect();
    match mode {
        Mode::Csv => {
            let headers: Vec<&str> = columns.iter().map(Column::key).collect();
            print_csv(w, &headers, &rows)
        }
        Mode::Table if rows.is_empty() => print_line(w, EMPTY),
        Mode::Table => {
            let headers: Vec<&str> = columns.iter().map(Column::label).collect();
            print_table(w, &headers, &rows, width)
        }
    }
}

/// A card: `Field | Value` rows in a table, and in CSV one row with the
/// wire keys as headers.
fn write_card<'a>(
    w: &mut impl Write,
    format: OutputFormat,
    width: TableWidth,
    fields: impl Iterator<Item = (&'a str, &'a str, Option<&'a Value>)>,
) -> Result<(), StdoutError> {
    let fields: Vec<_> = fields.collect();
    match format {
        OutputFormat::Csv => {
            let headers: Vec<&str> = fields.iter().map(|(key, _, _)| *key).collect();
            let row = fields
                .iter()
                .map(|(_, _, value)| Mode::Csv.text(*value))
                .collect();
            print_csv(w, &headers, &[row])
        }
        OutputFormat::Table | OutputFormat::Json => {
            let rows: Vec<Vec<String>> = fields
                .iter()
                .map(|(_, label, value)| vec![(*label).to_owned(), Mode::Table.text(*value)])
                .collect();
            print_table(w, &["Field", "Value"], &rows, width)
        }
    }
}

/// The items of `value`, none when it is not an array.
fn array(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// The records of a listing: a plain array, or a page object's `records`.
fn records(value: &Value) -> &[Value] {
    array(Some(value.get("records").unwrap_or(value)))
}

/// The page, page size and total of a page object that has records.
fn page_numbers(value: &Value) -> Option<(u64, u64, u64)> {
    let number = |key: &str| value.get(key).and_then(Value::as_u64);
    if records(value).is_empty() {
        return None;
    }
    Some((
        number("page")?,
        number("pageSize")?,
        number("totalRecords")?,
    ))
}

/// The remaining-records hint for a machine-readable page.
pub(super) fn paging_note(value: &Value, format: OutputFormat) -> Option<String> {
    if !matches!(format, OutputFormat::Json | OutputFormat::Csv) {
        return None;
    }
    let (page, page_size, total) = page_numbers(value)?;
    (page.saturating_mul(page_size) < total).then(|| {
        let (start, end) = super::print::shown_range(page, page_size, records(value).len());
        format!("Showing {start}-{end} of {total}; pass --page or --page-size for more.")
    })
}

/// The paging footer of a page read, when the value says which page it is
/// and the page has records.
fn footer(value: &Value) -> Option<String> {
    let (page, page_size, total) = page_numbers(value)?;
    Some(paging_footer(page, page_size, total, records(value).len()))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const COLUMNS: &[Column] = &[
        Column::new("id", "ID"),
        Column::new("monitored", "Monitored"),
    ];

    fn written(view: &View, format: OutputFormat, value: &Value) -> String {
        let mut out = Vec::new();
        write(&mut out, format, TableWidth::Full, view, value).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn columns_write_one_csv_row_per_item_under_the_wire_keys() {
        let view = View::Columns { columns: COLUMNS };
        let value = json!([{"id": 1, "monitored": true}, {"id": 2, "monitored": false}]);
        assert_eq!(
            written(&view, OutputFormat::Csv, &value),
            "id,monitored\n1,true\n2,false\n"
        );
    }

    #[test]
    fn a_table_labels_its_columns_and_reads_yes_no() {
        let view = View::Columns { columns: COLUMNS };
        let table = written(
            &view,
            OutputFormat::Table,
            &json!([{"id": 1, "monitored": true}]),
        );
        assert!(table.contains("ID"), "{table}");
        assert!(table.contains("Monitored"), "{table}");
        assert!(table.contains("Yes"), "{table}");
    }

    #[test]
    fn a_single_object_is_one_row() {
        let view = View::Columns { columns: COLUMNS };
        assert_eq!(
            written(&view, OutputFormat::Csv, &json!({"id": 4})),
            "id,monitored\n4,\n"
        );
    }

    #[test]
    fn an_empty_table_says_so_and_empty_csv_keeps_its_header() {
        let view = View::Columns { columns: COLUMNS };
        assert_eq!(
            written(&view, OutputFormat::Table, &json!([])),
            "No results.\n"
        );
        assert_eq!(
            written(&view, OutputFormat::Csv, &json!([])),
            "id,monitored\n"
        );
    }

    #[test]
    fn a_page_is_its_records_with_a_footer_only_in_tables() {
        let view = View::Page { columns: COLUMNS };
        let value = json!({
            "page": 2, "pageSize": 1, "totalRecords": 3, "records": [{"id": 1}]
        });
        let table = written(&view, OutputFormat::Table, &value);
        assert!(table.ends_with("Showing 2-2 of 3 · page 2/3\n"), "{table}");
        assert_eq!(
            written(&view, OutputFormat::Csv, &value),
            "id,monitored\n1,\n"
        );
    }

    #[test]
    fn a_whole_list_in_a_page_view_has_no_footer() {
        let view = View::Page { columns: COLUMNS };
        let table = written(&view, OutputFormat::Table, &json!([{"id": 1}]));
        assert!(table.contains('1'), "{table}");
        assert!(!table.contains("Showing"), "{table}");
    }

    #[test]
    fn a_page_whose_records_are_null_is_empty() {
        let view = View::Page { columns: COLUMNS };
        let value = json!({"page": 1, "pageSize": 1, "totalRecords": 3, "records": null});
        assert_eq!(written(&view, OutputFormat::Table, &value), "No results.\n");
        assert_eq!(paging_note(&value, OutputFormat::Json), None);
    }

    #[test]
    fn nested_rows_come_from_the_key() {
        let view = View::Nested {
            key: "failures",
            columns: COLUMNS,
        };
        assert_eq!(
            written(&view, OutputFormat::Csv, &json!({"failures": [{"id": 1}]})),
            "id,monitored\n1,\n"
        );
    }

    #[test]
    fn json_is_the_value_in_every_view() {
        let view = View::Columns { columns: COLUMNS };
        assert_eq!(
            written(&view, OutputFormat::Json, &json!([{"id": 1}])),
            "[\n  {\n    \"id\": 1\n  }\n]\n"
        );
    }

    #[test]
    fn a_json_only_view_is_json_in_any_format() {
        assert_eq!(
            written(&View::JsonOnly, OutputFormat::Table, &json!({"a": 1})),
            "{\n  \"a\": 1\n}\n"
        );
    }

    #[test]
    fn a_text_view_prints_its_text_as_is_and_json_whole() {
        let view = View::Text { key: "content" };
        let value = json!({"filename": "radarr.txt", "content": "one,two\r\nthree"});
        assert_eq!(
            written(&view, OutputFormat::Table, &value),
            "one,two\r\nthree\n"
        );
        let json: Value =
            serde_json::from_str(&written(&view, OutputFormat::Json, &value)).unwrap();
        assert_eq!(json, value);
        assert_eq!(written(&view, OutputFormat::Table, &json!({})), "");
    }

    #[test]
    fn a_fields_card_labels_its_fields_and_csv_uses_the_keys() {
        let view = View::Fields {
            fields: &[("title", "Title"), ("monitored", "Monitored")],
        };
        let value = json!({"title": "Heat", "monitored": true, "other": 1});
        let card = written(&view, OutputFormat::Table, &value);
        assert!(card.contains("Field"), "{card}");
        assert!(card.contains("Title"), "{card}");
        assert!(card.contains("Yes"), "{card}");
        assert!(!card.contains("other"), "{card}");
        assert_eq!(
            written(&view, OutputFormat::Csv, &value),
            "title,monitored\nHeat,true\n"
        );
    }

    #[test]
    fn an_all_fields_card_shows_every_key_sorted_and_never_json() {
        let value = json!({"tags": [1, 2], "enable": false});
        let card = written(&View::AllFields, OutputFormat::Table, &value);
        assert!(card.contains("enable"), "{card}");
        assert!(card.contains("1, 2"), "{card}");
        assert!(!card.contains('['), "{card}");
        assert_eq!(
            written(&View::AllFields, OutputFormat::Csv, &value),
            "enable,tags\nfalse,\"1, 2\"\n"
        );
    }

    #[test]
    fn a_receipt_view_writes_the_receipt() {
        let value = json!({"operation": "delete", "tagIds": [4], "count": 1, "queued": false});
        assert_eq!(
            written(&View::Receipt, OutputFormat::Csv, &value),
            "Operation,Tag ID,Count,Queued\ndelete,4,1,false\n"
        );
    }
}
