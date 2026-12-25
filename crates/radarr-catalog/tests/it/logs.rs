use radarr_catalog::Operation;
use radarr_catalog::ops::logs::{self, ListLogs, LogSource, ReadLogFile};
use radarr_core::client::LogQuery;
use radarr_core::models::LogLevel;
use radarr_core::testing::{Canned, InMemory};
use serde_json::json;

use crate::common::{self, sent};

/// Answers `GET route` with the plain text `body`.
fn text(server: &InMemory, route: &str, body: &str) {
    server.respond(common::method("GET"), route, Canned::ok().text(body));
}

fn files() -> serde_json::Value {
    json!([
        { "filename": "old.txt", "lastWriteTime": "2024-01-01T00:00:00Z" },
        { "filename": "new.txt", "lastWriteTime": "2024-01-02T00:00:00Z" }
    ])
}

#[tokio::test]
async fn list_logs_reads_one_page_at_a_level() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/log",
        &json!({ "page": 2, "pageSize": 10, "totalRecords": 11, "records": [{ "id": 1, "level": "warn" }] }),
    );

    let output = logs::List::handle(
        &client,
        ListLogs {
            query: LogQuery {
                level: Some(LogLevel::Warn),
            },
            paging: common::page(2, 10),
        },
    )
    .await
    .unwrap();

    assert_eq!(
        common::received(&server),
        [sent(
            "GET",
            "/api/v3/log",
            &[("page", "2"), ("pageSize", "10"), ("level", "warn")]
        )]
    );
    assert_eq!(output["total_records"], 11);
}

#[tokio::test]
async fn list_log_files_reads_the_application_files() {
    let (server, client) = common::start();
    common::ok(&server, "GET", "/api/v3/log/file", &files());

    logs::Files::handle(&client, LogSource::App).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/log/file", &[])]
    );
}

#[tokio::test]
async fn get_log_file_reads_the_named_file_and_keeps_its_tail() {
    let (server, client) = common::start();
    text(&server, "/api/v3/log/file/radarr.txt", "one\ntwo\nthree\n");

    let output = logs::File::handle(
        &client,
        ReadLogFile {
            source: LogSource::App,
            filename: Some("radarr.txt".to_owned()),
            tail: Some(1),
        },
    )
    .await
    .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/log/file/radarr.txt", &[])]
    );
    assert_eq!(
        output,
        json!({
            "filename": "radarr.txt", "totalLines": 3, "returnedLines": 1,
            "truncated": true, "content": "three\n"
        })
    );
}

#[tokio::test]
async fn get_log_file_reads_the_newest_update_file_when_none_is_named() {
    let (server, client) = common::start();
    common::ok(&server, "GET", "/api/v3/log/file/update", &files());
    text(&server, "/api/v3/log/file/update/new.txt", "done\n");

    let output = logs::File::handle(
        &client,
        ReadLogFile {
            source: LogSource::Update,
            ..ReadLogFile::default()
        },
    )
    .await
    .unwrap();

    assert_eq!(
        common::received(&server),
        [
            sent("GET", "/api/v3/log/file/update", &[]),
            sent("GET", "/api/v3/log/file/update/new.txt", &[])
        ]
    );
    assert_eq!(output["filename"], "new.txt");
}

#[tokio::test]
async fn get_log_file_reads_the_newest_application_file_when_none_is_named() {
    let (server, client) = common::start();
    common::ok(&server, "GET", "/api/v3/log/file", &files());
    text(&server, "/api/v3/log/file/new.txt", "started\n");

    logs::File::handle(&client, ReadLogFile::default())
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [
            sent("GET", "/api/v3/log/file", &[]),
            sent("GET", "/api/v3/log/file/new.txt", &[])
        ]
    );
}

#[tokio::test]
async fn get_log_file_without_any_file_fails_after_the_listing() {
    for (source, path, name) in [
        (LogSource::App, "/api/v3/log/file", "application"),
        (LogSource::Update, "/api/v3/log/file/update", "update"),
    ] {
        let (server, client) = common::start();
        common::ok(&server, "GET", path, &json!([]));
        let read = ReadLogFile {
            source,
            ..ReadLogFile::default()
        };

        let error = logs::File::handle(&client, read).await.unwrap_err();

        assert_eq!(
            error.to_string(),
            format!("Radarr has no {name} log files to read")
        );
        assert_eq!(common::received(&server), [sent("GET", path, &[])]);
    }
}
