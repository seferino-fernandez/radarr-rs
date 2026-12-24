use super::{Matching, requests_matching};
use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Error, Method, models};

#[tokio::test]
async fn logs_sends_paging_and_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/log",
        Canned::json(&serde_json::json!({
            "page": 2, "pageSize": 10, "totalRecords": 0, "records": []
        })),
    );
    let paging = radarr_core::client::Paging {
        page: Some(2),
        page_size: Some(10),
        sort_key: Some("time".to_owned()),
        sort_direction: Some(models::SortDirection::Descending),
    };
    let logs = common::client(&server)
        .logs()
        .list(
            paging,
            radarr_core::client::LogQuery {
                level: Some(models::LogLevel::Warn),
            },
        )
        .await
        .unwrap();
    assert_eq!(logs.page, Some(2));
    common::assert_query(
        &server,
        "GET",
        "/api/v3/log",
        &[
            ("page", "2"),
            ("pageSize", "10"),
            ("sortKey", "time"),
            ("sortDirection", "descending"),
            ("level", "warn"),
        ],
    );
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/log",
            &Matching {
                query: &[("page", "2"), ("pageSize", "10")],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn logs_sends_level_filter() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/log",
        Canned::json(&serde_json::json!({"records": []})),
    );
    let logs = common::client(&server)
        .logs()
        .list(
            radarr_core::client::Paging::default(),
            radarr_core::client::LogQuery {
                level: Some(models::LogLevel::Warn),
            },
        )
        .await
        .unwrap();
    assert_eq!(logs.records, vec![]);
    common::assert_query(&server, "GET", "/api/v3/log", &[("level", "warn")]);
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/log",
            &Matching {
                query: &[("level", "warn")],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn newest_log_files_read_their_own_listing() {
    let server = radarr_core::testing::InMemory::new();
    for (route, older, newer) in [
        ("/api/v3/log/file", "radarr.0.txt", "radarr.txt"),
        ("/api/v3/log/file/update", "update.0.txt", "update.txt"),
    ] {
        server.respond(
            Method::GET,
            route,
            Canned::json(&serde_json::json!([
                {"filename": older, "lastWriteTime": "2024-01-01T00:00:00Z"},
                {"filename": newer, "lastWriteTime": "2024-01-02T00:00:00Z"},
                {"filename": "", "lastWriteTime": "2024-01-03T00:00:00Z"}
            ])),
        );
    }
    let logs = common::client(&server);
    assert_eq!(
        logs.logs().newest_file().await.unwrap().as_deref(),
        Some("radarr.txt")
    );
    assert_eq!(
        logs.logs().newest_update_file().await.unwrap().as_deref(),
        Some("update.txt")
    );
    for route in ["/api/v3/log/file", "/api/v3/log/file/update"] {
        assert_eq!(
            requests_matching(
                &server,
                "GET",
                route,
                &Matching {
                    ..Matching::default()
                }
            ),
            1
        );
    }
}

#[tokio::test]
async fn newest_log_file_is_none_without_a_named_file() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/log/file",
        Canned::json(&serde_json::json!([])),
    );
    assert_eq!(
        common::client(&server).logs().newest_file().await.unwrap(),
        None
    );
}

#[tokio::test]
async fn logs_without_level_omits_filter() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/log",
        Canned::json(&serde_json::json!({"records": []})),
    );
    let logs = common::client(&server)
        .logs()
        .list(
            radarr_core::client::Paging::default(),
            radarr_core::client::LogQuery::default(),
        )
        .await
        .unwrap();
    assert_eq!(logs.records, vec![]);
    common::assert_query(&server, "GET", "/api/v3/log", &[]);
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/log",
            &Matching {
                missing: &["level"],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn log_files_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 1, "filename": "radarr.txt", "lastWriteTime": "2024-01-01T00:00:00Z"},
        {"id": 0, "filename": "radarr.0.txt", "lastWriteTime": "2023-12-01T00:00:00Z"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/log/file",
        Canned::status(200).with_json(&fixture),
    );
    let files = common::client(&server).logs().files().await.unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].id, Some(1));
    assert_eq!(
        files,
        serde_json::from_value::<Vec<models::LogFileResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/log/file", &[]);
}

#[tokio::test]
async fn log_file_returns_text_body() {
    let server = radarr_core::testing::InMemory::new();
    let body = "first line\r\nsecond line\n";
    server.respond(
        Method::GET,
        "/api/v3/log/file/radarr.txt",
        Canned::status(200).text(body),
    );
    assert_eq!(
        common::client(&server)
            .logs()
            .file("radarr.txt")
            .await
            .unwrap(),
        body
    );
    common::assert_query(&server, "GET", "/api/v3/log/file/radarr.txt", &[]);
}

#[tokio::test]
async fn log_file_returns_body_with_unknown_content_type() {
    let server = radarr_core::testing::InMemory::new();
    let body = "first line\nsecond line\n";
    server.respond(
        Method::GET,
        "/api/v3/log/file/radarr.txt",
        Canned::status(200).body(body),
    );
    assert_eq!(
        common::client(&server)
            .logs()
            .file("radarr.txt")
            .await
            .unwrap(),
        body
    );
    common::assert_query(&server, "GET", "/api/v3/log/file/radarr.txt", &[]);
}

#[tokio::test]
async fn log_file_not_found_maps_to_api_404() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/log/file/missing.txt",
        Canned::status(404).text("missing"),
    );
    let error = common::client(&server)
        .logs()
        .file("missing.txt")
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Api(api) if api.status() == 404));
    common::assert_query(&server, "GET", "/api/v3/log/file/missing.txt", &[]);
}

#[tokio::test]
async fn log_file_rejects_empty_filename_without_request() {
    let server = radarr_core::testing::InMemory::new();
    server.fallback(Canned::status(200));
    let error = common::client(&server).logs().file("").await.unwrap_err();
    assert!(
        matches!(error, Error::InvalidInput { message, .. } if message == "log filename must not be empty")
    );
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn update_log_files_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 2, "filename": "radarr.update.txt", "lastWriteTime": "2024-01-01T00:00:00Z"},
        {"id": 0, "filename": "radarr.update.0.txt", "lastWriteTime": "2023-12-01T00:00:00Z"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/log/file/update",
        Canned::status(200).with_json(&fixture),
    );
    let files = common::client(&server).logs().update_files().await.unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].id, Some(2));
    assert_eq!(
        files,
        serde_json::from_value::<Vec<models::LogFileResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/log/file/update", &[]);
}

#[tokio::test]
async fn update_log_file_returns_text_body() {
    let server = radarr_core::testing::InMemory::new();
    let body = "update started\nupdate complete\n";
    server.respond(
        Method::GET,
        "/api/v3/log/file/update/radarr.update.txt",
        Canned::status(200).text(body),
    );
    assert_eq!(
        common::client(&server)
            .logs()
            .update_file("radarr.update.txt")
            .await
            .unwrap(),
        body
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/log/file/update/radarr.update.txt",
        &[],
    );
}

#[tokio::test]
async fn update_log_file_rejects_empty_filename_without_request() {
    let server = radarr_core::testing::InMemory::new();
    server.fallback(Canned::status(200));
    let error = common::client(&server)
        .logs()
        .update_file("")
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::InvalidInput { message, .. } if message == "log filename must not be empty")
    );
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn log_file_encodes_filename_as_a_path_segment() {
    let server = radarr_core::testing::InMemory::new();
    let body = "line one\r\nline two\n";
    server.respond(
        Method::GET,
        "/api/v3/log/file/radarr%201.txt",
        Canned::status(200).text(body),
    );
    let text = common::client(&server)
        .logs()
        .file("radarr 1.txt")
        .await
        .unwrap();
    assert_eq!(text, body);
    common::assert_query(&server, "GET", "/api/v3/log/file/radarr%201.txt", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/log/file/radarr%201.txt",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn update_log_file_encodes_filename_as_a_path_segment() {
    let server = radarr_core::testing::InMemory::new();
    let body = "line one\r\nline two\n";
    server.respond(
        Method::GET,
        "/api/v3/log/file/update/radarr%201.txt",
        Canned::status(200).text(body),
    );
    let text = common::client(&server)
        .logs()
        .update_file("radarr 1.txt")
        .await
        .unwrap();
    assert_eq!(text, body);
    common::assert_query(
        &server,
        "GET",
        "/api/v3/log/file/update/radarr%201.txt",
        &[],
    );
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/log/file/update/radarr%201.txt",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}
