//! CLI log tests against Radarr-shaped responses.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use crate::common::Radarr;

fn entry() -> Value {
    json!({
        "id": 17,
        "time": "2026-09-26T12:34:56-07:00",
        "level": "warn",
        "logger": "Radarr.Core.MediaFiles.DiskScanService",
        "message": "Unable to scan movie folder: permission denied",
        "method": "Scan",
        "exceptionType": "System.UnauthorizedAccessException",
        "exception": "Permission denied for /movies"
    })
}

/// Queues `body` as JSON for `GET route`.
#[track_caller]
fn json_at(server: &Radarr, route: &str, body: &Value) {
    server.respond(Method::GET, route, Canned::json(body));
}

/// Queues `text` for `GET route`.
fn text_at(server: &Radarr, route: &str, text: &str) {
    server.respond(Method::GET, route, Canned::ok().text(text));
}

/// Every request `server` received, as `METHOD path?k=v&...` in order.
fn sent(server: &Radarr) -> Vec<String> {
    server
        .requests()
        .iter()
        .map(|request| {
            let query: Vec<String> = request
                .query()
                .iter()
                .map(|(key, value)| format!("{key}={value}"))
                .collect();
            if query.is_empty() {
                format!("{} {}", request.method(), request.path())
            } else {
                format!(
                    "{} {}?{}",
                    request.method(),
                    request.path(),
                    query.join("&")
                )
            }
        })
        .collect()
}

#[test]
fn list_json_prints_the_items_envelope() {
    let server = Radarr::new();
    let envelope = json!({"page": 1, "pageSize": 50, "totalRecords": 31, "records": [entry()]});
    json_at(&server, "/api/v3/log", &envelope);
    let run = server.run(["logs", "list", "--level", "warn", "--output", "json"]);
    let parsed: Value = serde_json::from_str(run.success()).expect("JSON output");
    let mut expected = entry();
    expected["time"] = json!("2026-09-26T19:34:56Z");
    assert_eq!(
        parsed,
        json!({"items": [expected], "count": 1, "page": 1, "page_size": 50, "total_records": 31})
    );
    assert_eq!(
        sent(&server),
        ["GET /api/v3/log?page=1&pageSize=50&level=warn"]
    );
}

#[test]
fn list_defaults_send_paging_and_no_sort_params() {
    let server = Radarr::new();
    json_at(&server, "/api/v3/log", &json!({"records": []}));
    assert_eq!(server.run(["logs", "list"]).success(), "No results.\n");
    assert_eq!(sent(&server), ["GET /api/v3/log?page=1&pageSize=50"]);
}

#[test]
fn list_sends_paging_and_level_params() {
    let server = Radarr::new();
    json_at(&server, "/api/v3/log", &json!({"records": []}));
    let run = server.run([
        "logs",
        "list",
        "--page",
        "2",
        "--page-size",
        "5",
        "--level",
        "warn",
    ]);
    assert_eq!(run.success(), "No results.\n");
    assert_eq!(
        sent(&server),
        ["GET /api/v3/log?page=2&pageSize=5&level=warn"]
    );
}

#[test]
fn list_table_shows_full_message_and_paging_footer() {
    let server = Radarr::new();
    json_at(
        &server,
        "/api/v3/log",
        &json!({"page": 2, "pageSize": 10, "records": [entry()], "totalRecords": 31}),
    );
    let run = server.run(["logs", "list", "--page", "2", "--page-size", "10"]);
    let out = run.success();
    assert!(
        out.contains("Unable to scan movie folder: permission denied"),
        "{out}"
    );
    assert!(out.contains("Showing 11-11 of 31 · page 2/4"), "{out}");
    assert_eq!(sent(&server), ["GET /api/v3/log?page=2&pageSize=10"]);
}

#[test]
fn list_csv_writes_the_view_columns_under_their_wire_keys_with_times_in_utc() {
    let server = Radarr::new();
    json_at(&server, "/api/v3/log", &json!({"records": [entry()]}));
    let run = server.run(["logs", "list", "--output", "csv"]);
    let out = run.success();
    let mut lines = out.lines();
    let header = lines.next().expect("a header row");
    assert!(
        header.contains("time") && header.contains("message"),
        "{out}"
    );
    assert!(
        lines
            .next()
            .is_some_and(|row| row.contains("2026-09-26T19:34:56Z")),
        "{out}"
    );
    assert_eq!(sent(&server).len(), 1);
}

#[test]
fn files_selects_application_or_update_endpoint() {
    let server = Radarr::new();
    let file = json!({
        "id": 8,
        "filename": "radarr.txt",
        "lastWriteTime": "2026-09-26T12:34:56-07:00",
        "contentsUrl": "/api/v3/log/file/radarr.txt",
        "downloadUrl": "/api/v3/log/file/radarr.txt?download=true"
    });
    json_at(&server, "/api/v3/log/file", &json!([file]));
    json_at(&server, "/api/v3/log/file/update", &json!([]));
    let run = server.run(["logs", "files", "--output", "csv"]);
    let out = run.success();
    assert!(out.contains("radarr.txt"), "{out}");
    assert_eq!(
        server
            .run(["logs", "files", "--source", "update"])
            .success(),
        "No results.\n"
    );
    assert_eq!(
        sent(&server),
        ["GET /api/v3/log/file", "GET /api/v3/log/file/update"]
    );
}

/// What a successful `logs file` run printed in its default format: the log
/// text as is.
fn content(run: &crate::common::Run) -> &str {
    run.success()
}

#[test]
fn file_without_filename_reads_newest_and_preserves_text() {
    let server = Radarr::new();
    json_at(
        &server,
        "/api/v3/log/file",
        &json!([
            {"filename": "radarr.1.txt", "lastWriteTime": "2026-09-25T12:00:00Z"},
            {"filename": "radarr.txt", "lastWriteTime": "2026-09-26T12:00:00Z"}
        ]),
    );
    text_at(
        &server,
        "/api/v3/log/file/radarr.txt",
        "first\r\nsecond\r\n",
    );
    assert_eq!(
        content(&server.run(["logs", "file"])),
        "first\r\nsecond\r\n"
    );
    assert_eq!(
        sent(&server),
        ["GET /api/v3/log/file", "GET /api/v3/log/file/radarr.txt"]
    );
}

#[test]
fn file_prints_raw_text_by_default_and_rejects_csv_before_any_request() {
    let server = Radarr::new();
    text_at(
        &server,
        "/api/v3/log/file/radarr.txt",
        "first,raw line\nsecond,raw line\n",
    );
    let run = server.run(["logs", "file", "radarr.txt", "--output", "csv"]);
    assert_eq!(
        run.failure(2),
        "radarr: `logs file` cannot write --output csv; it supports table, json\n"
    );
    assert_eq!(run.out, "");
    assert_eq!(sent(&server), [] as [&str; 0]);
    for args in [
        &["logs", "file", "radarr.txt"][..],
        &["logs", "file", "radarr.txt", "--output", "table"][..],
    ] {
        assert_eq!(
            content(&server.run(args.iter().copied())),
            "first,raw line\nsecond,raw line\n"
        );
    }
}

#[test]
fn update_file_without_filename_reads_newest_update_log() {
    let server = Radarr::new();
    json_at(
        &server,
        "/api/v3/log/file/update",
        &json!([
            {"filename": "radarr.update.1.txt", "lastWriteTime": "2026-09-25T12:00:00Z"},
            {"filename": "radarr.update.txt", "lastWriteTime": "2026-09-26T12:00:00Z"}
        ]),
    );
    text_at(
        &server,
        "/api/v3/log/file/update/radarr.update.txt",
        "newest update log\n",
    );
    text_at(
        &server,
        "/api/v3/log/file/radarr.update.txt",
        "wrong family\n",
    );
    assert_eq!(
        content(&server.run(["logs", "file", "--source", "update"])),
        "newest update log\n"
    );
    assert_eq!(
        sent(&server),
        [
            "GET /api/v3/log/file/update",
            "GET /api/v3/log/file/update/radarr.update.txt"
        ]
    );
}

#[test]
fn named_update_file_reads_update_endpoint() {
    let server = Radarr::new();
    text_at(
        &server,
        "/api/v3/log/file/update/radarr.update.txt",
        "named update log\n",
    );
    text_at(
        &server,
        "/api/v3/log/file/radarr.update.txt",
        "wrong family\n",
    );
    assert_eq!(
        content(&server.run(["logs", "file", "radarr.update.txt", "--source", "update"])),
        "named update log\n"
    );
    assert_eq!(
        sent(&server),
        ["GET /api/v3/log/file/update/radarr.update.txt"]
    );
}

#[test]
fn file_tail_reports_line_counts() {
    let server = Radarr::new();
    text_at(
        &server,
        "/api/v3/log/file/radarr.txt",
        "first\nsecond\nthird\n",
    );
    let run = server.run(["logs", "file", "radarr.txt", "--tail", "2", "-o", "json"]);
    let parsed: Value = serde_json::from_str(run.success()).expect("JSON output");
    assert_eq!(
        parsed,
        json!({
            "filename": "radarr.txt", "totalLines": 3, "returnedLines": 2,
            "truncated": true, "content": "second\nthird\n"
        })
    );
    assert_eq!(sent(&server), ["GET /api/v3/log/file/radarr.txt"]);
}

#[test]
fn the_newest_file_without_any_file_is_a_runtime_error() {
    for (source, path, name) in [
        ("app", "/api/v3/log/file", "application"),
        ("update", "/api/v3/log/file/update", "update"),
    ] {
        let server = Radarr::new();
        json_at(&server, path, &json!([]));
        let run = server.run(["logs", "file", "--source", source]);
        assert_eq!(
            run.failure(1),
            format!("radarr: Radarr has no {name} log files to read\n")
        );
        assert_eq!(sent(&server), [format!("GET {path}")]);
    }
}
