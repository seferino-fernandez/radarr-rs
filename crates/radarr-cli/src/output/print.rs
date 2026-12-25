//! The JSON, table and CSV printers.

use std::io::{self, IsTerminal, Write};

use comfy_table::{ContentArrangement, Row, Table};
use serde::Serialize;

use super::StdoutError;

/// Writes `data` as pretty JSON and a final newline.
pub(crate) fn print_json<T: Serialize + ?Sized>(
    w: &mut impl Write,
    data: &T,
) -> Result<(), StdoutError> {
    serde_json::to_writer_pretty(&mut *w, data).map_err(|error| {
        let kind = error.io_error_kind().unwrap_or(io::ErrorKind::Other);
        StdoutError(io::Error::new(kind, error))
    })?;
    print_line(w, "")
}

/// Writes one line.
pub(crate) fn print_line(w: &mut impl Write, line: &str) -> Result<(), StdoutError> {
    writeln!(w, "{line}").map_err(StdoutError)
}

/// Writes `text` as is, adding a final newline when it lacks one.
pub(crate) fn print_raw(w: &mut impl Write, text: &str) -> Result<(), StdoutError> {
    w.write_all(text.as_bytes())
        .and_then(|()| {
            if !text.is_empty() && !text.ends_with('\n') {
                w.write_all(b"\n")
            } else {
                Ok(())
            }
        })
        .map_err(StdoutError)
}

/// How wide a table may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TableWidth {
    /// Never cuts a cell, for output another program reads.
    Full,
    /// Fits this many terminal columns, cutting cells with an ellipsis.
    Terminal(u16),
}

impl TableWidth {
    /// The terminal's width when the process's stdout is one, otherwise
    /// [`TableWidth::Full`].
    pub(crate) fn detect() -> Self {
        if io::stdout().is_terminal() {
            Self::of_terminal(Table::new().width())
        } else {
            Self::Full
        }
    }

    /// The width of a terminal that reports `columns`, taken as 80 when it
    /// reports none or 0.
    fn of_terminal(columns: Option<u16>) -> Self {
        Self::Terminal(columns.filter(|columns| *columns > 0).unwrap_or(80))
    }
}

fn build_table(headers: &[&str], rows: &[Vec<String>], width: TableWidth) -> Table {
    let mut table = Table::new();
    table.set_content_arrangement(ContentArrangement::Dynamic);
    table.set_truncation_indicator("…");
    // The width comes from `width`, not from whether this process's stdout
    // is a terminal.
    table.force_no_tty();
    if let TableWidth::Terminal(columns) = width {
        table.set_width(columns);
    }
    table.set_header(headers);
    for row in rows {
        let mut built = Row::from(row.iter().map(|cell| match width {
            TableWidth::Full => one_line(cell),
            TableWidth::Terminal(_) => inert(&one_line(cell)),
        }));
        built.max_height(1);
        table.add_row(built);
    }
    table
}

/// A cell on one line: line breaks become spaces.
fn one_line(cell: &str) -> String {
    cell.replace("\r\n", " ").replace(['\r', '\n'], " ")
}

/// A cell a terminal only displays: a control character, which could move the
/// cursor or change the colours, is written as its escape, such as `\u{1b}`.
fn inert(cell: &str) -> String {
    let mut shown = String::with_capacity(cell.len());
    for character in cell.chars() {
        if character.is_control() {
            shown.extend(character.escape_default());
        } else {
            shown.push(character);
        }
    }
    shown
}

/// Writes a table of one-line rows.
pub(crate) fn print_table(
    w: &mut impl Write,
    headers: &[&str],
    rows: &[Vec<String>],
    width: TableWidth,
) -> Result<(), StdoutError> {
    print_line(w, &build_table(headers, rows, width).to_string())
}

fn write_csv_field(w: &mut impl Write, field: &str) -> io::Result<()> {
    if !field.contains([',', '"', '\n', '\r']) {
        return w.write_all(field.as_bytes());
    }
    w.write_all(b"\"")?;
    for (index, part) in field.split('"').enumerate() {
        if index > 0 {
            w.write_all(b"\"\"")?;
        }
        w.write_all(part.as_bytes())?;
    }
    w.write_all(b"\"")
}

/// Writes one CSV row, quoting fields that hold `,`, `"`, `\n` or `\r`.
pub(crate) fn write_csv_row<'a>(
    w: &mut impl Write,
    fields: impl IntoIterator<Item = &'a str>,
) -> Result<(), StdoutError> {
    let write = || {
        for (index, field) in fields.into_iter().enumerate() {
            if index > 0 {
                w.write_all(b",")?;
            }
            write_csv_field(w, field)?;
        }
        w.write_all(b"\n")
    };
    write().map_err(StdoutError)
}

/// Writes a CSV header row and one row per entry of `rows`.
pub(crate) fn print_csv(
    w: &mut impl Write,
    headers: &[&str],
    rows: &[Vec<String>],
) -> Result<(), StdoutError> {
    write_csv_row(w, headers.iter().copied())?;
    for row in rows {
        write_csv_row(w, row.iter().map(String::as_str))?;
    }
    Ok(())
}

/// First and last record numbers displayed on a page.
pub(super) fn shown_range(page: u64, page_size: u64, shown: usize) -> (u64, u64) {
    let shown = u64::try_from(shown).unwrap_or(u64::MAX);
    let start = page
        .saturating_sub(1)
        .saturating_mul(page_size)
        .saturating_add(1);
    let end = start.saturating_add(shown).saturating_sub(1);
    (start, end)
}

/// The table footer of a page: the records shown out of `total`, and the page
/// number over the page count unless `page_size` is zero.
pub(crate) fn paging_footer(page: u64, page_size: u64, total: u64, shown: usize) -> String {
    let (start, end) = shown_range(page, page_size, shown);
    match total.div_ceil(page_size.max(1)) {
        pages if page_size > 0 => {
            format!("Showing {start}-{end} of {total} · page {page}/{pages}")
        }
        _ => format!("Showing {start}-{end} of {total} · page {page}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn escape_csv_field(field: &str) -> String {
        let mut out = Vec::new();
        write_csv_field(&mut out, field).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn escape_csv_plain() {
        assert_eq!(escape_csv_field("hello"), "hello");
    }

    #[test]
    fn escape_csv_with_comma() {
        assert_eq!(escape_csv_field("hello,world"), "\"hello,world\"");
    }

    #[test]
    fn escape_csv_with_quotes() {
        assert_eq!(escape_csv_field(r#"say "hi""#), r#""say ""hi""""#);
    }

    #[test]
    fn escape_csv_with_newline() {
        assert_eq!(escape_csv_field("line1\nline2"), "\"line1\nline2\"");
    }

    #[test]
    fn escape_csv_with_carriage_return() {
        assert_eq!(escape_csv_field("a\rb"), "\"a\rb\"");
    }

    #[test]
    fn escape_csv_with_comma_and_quotes() {
        assert_eq!(escape_csv_field(r#"a,"b""#), r#""a,""b""""#);
    }

    #[test]
    fn csv_rows_end_with_a_newline_and_keep_empty_fields() {
        let mut out = Vec::new();
        let rows = [
            vec!["1".to_owned(), String::new()],
            vec!["a,b".to_owned(), "x".to_owned()],
        ];
        print_csv(&mut out, &["ID", "Name"], &rows).unwrap();
        assert_eq!(out, b"ID,Name\n1,\n\"a,b\",x\n");
    }

    #[test]
    fn a_full_width_table_never_cuts_a_cell() {
        let long = "/a/path/long/enough/to/be/cut/in/a/narrow/terminal/".repeat(4);
        let rendered = build_table(&["Path"], &[vec![long.clone()]], TableWidth::Full).to_string();
        assert!(rendered.contains(&long), "{rendered}");
        assert!(!rendered.contains('…'), "{rendered}");
    }

    #[test]
    fn a_table_cell_stays_on_one_line() {
        let rendered = build_table(
            &["Message"],
            &[vec!["first\r\nsecond\nthird\rfourth".to_owned()]],
            TableWidth::Full,
        )
        .to_string();
        assert!(rendered.contains("first second third fourth"), "{rendered}");
    }

    #[test]
    fn only_a_terminal_gets_control_characters_as_escapes() {
        let sent = "red \u{1b}[31m, bell \u{7}, tab \t, c1 \u{9b}, é …";
        let table = |width| build_table(&["Title"], &[vec![sent.to_owned()]], width).to_string();
        let on_a_terminal = table(TableWidth::Terminal(120));
        assert!(
            on_a_terminal.contains(r"red \u{1b}[31m, bell \u{7}, tab \t, c1 \u{9b}, é …"),
            "{on_a_terminal}"
        );
        assert!(table(TableWidth::Full).contains(sent));
    }

    #[test]
    fn footer_first_page() {
        assert_eq!(
            paging_footer(1, 20, 199, 20),
            "Showing 1-20 of 199 · page 1/10"
        );
    }

    #[test]
    fn footer_last_partial_page() {
        assert_eq!(
            paging_footer(10, 20, 199, 19),
            "Showing 181-199 of 199 · page 10/10"
        );
    }

    #[test]
    fn footer_single_page() {
        assert_eq!(paging_footer(1, 20, 7, 7), "Showing 1-7 of 7 · page 1/1");
    }

    #[test]
    fn footer_page_size_zero_guarded() {
        let line = paging_footer(1, 0, 7, 7);
        assert_eq!(line, "Showing 1-7 of 7 · page 1");
    }

    #[test]
    fn truncates_wide_cell_at_forced_width() {
        let headers = ["Name", "Path"];
        let rows = vec![vec![
            "Movie".to_string(),
            "/very/long/library/path/that/will/not/fit/in/a/narrow/terminal/at/all".to_string(),
        ]];
        let rendered = build_table(&headers, &rows, TableWidth::Terminal(40)).to_string();

        assert!(rendered.contains('…'), "{rendered}");
        for line in rendered.lines() {
            assert!(line.chars().count() <= 40, "{line:?}");
        }
    }

    #[test]
    fn a_terminal_without_a_known_width_is_eighty_columns_wide() {
        for (reported, columns) in [(Some(120), 120), (Some(0), 80), (None, 80)] {
            assert_eq!(
                TableWidth::of_terminal(reported),
                TableWidth::Terminal(columns),
                "{reported:?}"
            );
        }
    }

    #[test]
    fn no_truncation_when_content_fits() {
        let headers = ["Name", "Status"];
        let rows = vec![vec!["Movie".to_string(), "Active".to_string()]];
        let rendered = build_table(&headers, &rows, TableWidth::Terminal(120)).to_string();

        assert!(!rendered.contains('…'), "{rendered}");
        assert!(rendered.contains("Movie"));
        assert!(rendered.contains("Active"));
    }

    #[test]
    fn print_raw_adds_only_a_missing_newline() {
        let mut out = Vec::new();
        print_raw(&mut out, "a").unwrap();
        print_raw(&mut out, "b\n").unwrap();
        print_raw(&mut out, "").unwrap();
        assert_eq!(out, b"a\nb\n");
    }
}
