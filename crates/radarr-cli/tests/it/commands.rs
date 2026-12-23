//! End-to-end CLI command tests against Radarr-shaped HTTP responses.

use std::cell::RefCell;
use std::process::{ExitCode, ExitStatus, Output};

use assert_cmd::assert::Assert;
use predicates::prelude::PredicateBooleanExt;
use radarr_core::Method;
use radarr_core::testing::{Canned, RequestSpec};
use serde_json::{Value, json};

use crate::common::Radarr;

#[test]
fn custom_formats_bulk_delete_sends_ids_and_prints_receipt() {
    let server = Server::new();
    server
        .mock(Method::DELETE, "/api/v3/customformat/bulk")
        .body(&json!({"ids": [1, 2]}))
        .times(3)
        .reply(Canned::status(200));
    let args = ["-y", "custom-formats", "bulk-delete", "--ids", "1,2"];
    let table = stdout_of(radarr(&server).args(args));
    assert!(
        table.contains("Custom Format ID") && table.contains("bulk-delete"),
        "{table}"
    );
    let output = stdout_of(radarr(&server).args([&["--output", "json"][..], &args].concat()));
    let receipt: Value = serde_json::from_str(&output).expect("JSON receipt");
    assert_eq!(
        receipt,
        json!({"operation": "bulk-delete", "customFormatIds": [1, 2], "count": 2, "queued": false})
    );
    let csv = stdout_of(radarr(&server).args([&["--output", "csv"][..], &args].concat()));
    assert_eq!(
        csv,
        "Operation,Custom Format ID,Count,Queued\nbulk-delete,1,2,false\nbulk-delete,2,2,false\n"
    );
    server.verify();
}

#[test]
fn custom_formats_bulk_edit_sends_flag_and_prints_returned_formats() {
    let server = Server::new();
    let response = json!([
        {"id": 1, "name": "x265", "includeCustomFormatWhenRenaming": false, "specifications": []},
        {"id": 2, "name": "HDR", "includeCustomFormatWhenRenaming": false, "specifications": []}
    ]);
    server
        .mock(Method::PUT, "/api/v3/customformat/bulk")
        .body(&json!({"ids": [1, 2], "includeCustomFormatWhenRenaming": false}))
        .times(2)
        .reply(Canned::status(200).with_json(&response));
    let args = [
        "custom-formats",
        "bulk-edit",
        "--ids",
        "1,2",
        "--include-custom-format-when-renaming",
        "false",
    ];
    let table = stdout_of(radarr(&server).args(args));
    assert!(table.contains("x265") && table.contains("HDR"), "{table}");
    let output = stdout_of(radarr(&server).args([&["--output", "json"][..], &args].concat()));
    let actual: Value = serde_json::from_str(&output).expect("JSON formats");
    assert_eq!(actual, response);
    server.verify();
}

/// The CLI run in-process against `server`.
fn radarr(server: &Server) -> Cmd<'_> {
    Cmd {
        radarr: &server.radarr,
        args: Vec::new(),
        stdin: String::new(),
    }
}

/// A manual movie refresh that has finished.
fn refresh_movie() -> Value {
    json!({
        "id": 7,
        "name": "RefreshMovie",
        "commandName": "Refresh Movie",
        "message": "Completed",
        "body": {
            "movieIds": [42],
            "isNewMovie": false,
            "sendUpdatesToClient": true,
            "updateScheduledTask": true,
            "completionMessage": "Completed",
            "requiresDiskAccess": false,
            "isExclusive": false,
            "isTypeExclusive": false,
            "isLongRunning": false,
            "name": "RefreshMovie",
            "trigger": "manual",
            "suppressMessages": false
        },
        "priority": "normal",
        "status": "completed",
        "result": "successful",
        "queued": "2026-01-14T04:29:53Z",
        "started": "2026-01-14T04:29:53Z",
        "ended": "2026-01-14T04:30:00Z",
        "duration": "00:00:07.0412345",
        "trigger": "manual",
        "stateChangeTime": "2026-01-14T04:29:53Z",
        "sendUpdatesToClient": true,
        "updateScheduledTask": true,
        "lastExecutionTime": "2026-01-14T04:30:00Z"
    })
}

/// A scheduled RSS sync that is still running.
fn rss_sync() -> Value {
    json!({
        "id": 8,
        "name": "RssSync",
        "commandName": "Rss Sync",
        "message": "Starting RSS Sync",
        "body": {
            "sendUpdatesToClient": false,
            "updateScheduledTask": true,
            "completionMessage": "Completed",
            "requiresDiskAccess": false,
            "isExclusive": false,
            "isTypeExclusive": true,
            "isLongRunning": false,
            "name": "RssSync",
            "trigger": "scheduled",
            "suppressMessages": false
        },
        "priority": "low",
        "status": "started",
        "result": "unknown",
        "queued": "2026-01-14T04:35:00Z",
        "started": "2026-01-14T04:35:00Z",
        "ended": null,
        "trigger": "scheduled",
        "stateChangeTime": "2026-01-14T04:35:00Z",
        "sendUpdatesToClient": false,
        "updateScheduledTask": true
    })
}

fn mock_json(server: &Server, route: &str, body: &Value) {
    server
        .mock(Method::GET, route)
        .times(1)
        .reply(Canned::status(200).with_json(&body));
}

#[expect(clippy::expect_used, reason = "the CLI prints UTF-8")]
fn stdout_of(command: &mut Cmd<'_>) -> String {
    let output = command.assert().success().get_output().stdout.clone();
    String::from_utf8(output).expect("utf-8 stdout")
}

/// A manual movies search Radarr has just queued for movies 1 and 2.
fn movies_search_queued() -> Value {
    json!({
        "id": 9,
        "name": "MoviesSearch",
        "commandName": "Movies Search",
        "body": {
            "movieIds": [1, 2],
            "sendUpdatesToClient": true,
            "updateScheduledTask": true,
            "completionMessage": "Completed",
            "requiresDiskAccess": false,
            "isExclusive": false,
            "isTypeExclusive": false,
            "isLongRunning": false,
            "name": "MoviesSearch",
            "trigger": "manual",
            "suppressMessages": false
        },
        "priority": "normal",
        "status": "queued",
        "result": "unknown",
        "queued": "2026-01-14T04:40:00Z",
        "trigger": "manual",
        "stateChangeTime": "2026-01-14T04:40:00Z",
        "sendUpdatesToClient": true,
        "updateScheduledTask": true
    })
}

#[test]
fn search_movies_comma_delimited_movie_ids_post_one_movies_search_and_exit_queued() {
    let server = Server::new();
    server
        .mock(Method::POST, "/api/v3/command")
        .body(&json!({"name": "MoviesSearch", "movieIds": [1, 2]}))
        .times(1)
        .reply(Canned::status(201).with_json(&movies_search_queued()));
    let output = radarr(&server)
        .args([
            "--output",
            "json",
            "commands",
            "search-movies",
            "--movie-ids",
            "1,2",
        ])
        .assert()
        .code(4)
        .stderr("radarr: search queued as command 9; follow it with `radarr commands get 9`\n")
        .get_output()
        .stdout
        .clone();
    let printed: Value = serde_json::from_slice(&output).expect("JSON stdout");
    assert_eq!(
        printed,
        json!({"operation": "search", "commandIds": [9], "count": 1, "queued": true})
    );
    server.verify();
}

#[test]
fn rss_sync_exits_queued_with_a_queued_receipt() {
    let server = Server::new();
    server
        .mock(Method::POST, "/api/v3/command")
        .body(&json!({"name": "RssSync"}))
        .times(2)
        .reply(Canned::status(201).with_json(&rss_sync()));
    for (format, expected) in [
        (
            "json",
            "{\n  \"operation\": \"rss-sync\",\n  \"commandIds\": [\n    8\n  ],\n  \"count\": 1,\n  \"queued\": true\n}\n",
        ),
        (
            "csv",
            "Operation,Command ID,Count,Queued\nrss-sync,8,1,true\n",
        ),
    ] {
        radarr(&server)
            .args(["-o", format, "commands", "rss-sync"])
            .assert()
            .code(4)
            .stdout(expected)
            .stderr(
                "radarr: rss-sync queued as command 8; follow it with `radarr commands get 8`\n",
            );
    }
    server.verify();
}

#[test]
fn list_table_shows_command_name_and_ended_columns() {
    let server = Server::new();
    mock_json(
        &server,
        "/api/v3/command",
        &json!([refresh_movie(), rss_sync()]),
    );
    let stdout = stdout_of(radarr(&server).args(["commands", "list"]));
    assert!(
        stdout.lines().any(|line| {
            ["ID", "Name", "Status", "Queued", "Ended"]
                .iter()
                .all(|h| line.contains(h))
        }),
        "header line: {stdout}"
    );
    assert!(stdout.contains("RefreshMovie"), "{stdout}");
    assert!(stdout.contains("RssSync"), "{stdout}");
    server.verify();
}

#[test]
fn list_csv_has_the_wire_keys_and_values() {
    let server = Server::new();
    mock_json(
        &server,
        "/api/v3/command",
        &json!([refresh_movie(), rss_sync()]),
    );
    radarr(&server)
        .args(["commands", "list", "--output", "csv"])
        .assert()
        .success()
        .stdout(
            "id,name,status,result,trigger,queued,ended,message\n\
             7,RefreshMovie,completed,successful,manual,2026-01-14T04:29:53Z,2026-01-14T04:30:00Z,Completed\n\
             8,RssSync,started,unknown,scheduled,2026-01-14T04:35:00Z,,Starting RSS Sync\n",
        );
    server.verify();
}

#[test]
fn list_filters_with_no_match_print_empty_state() {
    let server = Server::new();
    mock_json(
        &server,
        "/api/v3/command",
        &json!([refresh_movie(), rss_sync()]),
    );
    radarr(&server)
        .args([
            "commands",
            "list",
            "--trigger",
            "manual",
            "--status",
            "started",
        ])
        .assert()
        .success()
        .stdout("No results.\n");
    server.verify();
}

#[test]
fn list_empty_table_has_friendly_message() {
    let server = Server::new();
    mock_json(&server, "/api/v3/command", &json!([]));
    radarr(&server)
        .args(["commands", "list"])
        .assert()
        .success()
        .stdout("No results.\n");
    server.verify();
}

#[test]
fn get_json_is_the_command_object() {
    let server = Server::new();
    mock_json(&server, "/api/v3/command/7", &refresh_movie());
    let output = radarr(&server)
        .args(["commands", "get", "7", "--output", "json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let parsed: Value = serde_json::from_slice(&output).expect("JSON output");
    assert_eq!(parsed, refresh_movie());
    server.verify();
}

#[test]
fn movies_delete_json_prints_receipt() {
    let server = Server::new();
    server
        .mock(Method::DELETE, "/api/v3/movie/5")
        .query("deleteFiles", "false")
        .times(1)
        .reply(Canned::status(200));
    radarr(&server)
        .args(["--output", "json", "-y", "movies", "delete", "5"])
        .assert()
        .success()
        .stdout(
            "{\n  \"operation\": \"delete\",\n  \"movieIds\": [\n    5\n  ],\n  \"count\": 1,\n  \"queued\": false\n}\n",
        );
    server.verify();
}

#[test]
fn movies_bulk_delete_csv_prints_one_row_per_id() {
    let server = Server::new();
    server
        .mock(Method::DELETE, "/api/v3/movie/editor")
        .times(1)
        .reply(Canned::status(200));
    radarr(&server)
        .args([
            "--output",
            "csv",
            "-y",
            "movies",
            "bulk-delete",
            "--ids",
            "1,2",
        ])
        .assert()
        .success()
        .stdout(
            "Operation,Movie ID,Count,Queued\n\
             bulk-delete,1,2,false\n\
             bulk-delete,2,2,false\n",
        );
    server.verify();
}

#[test]
fn exclusions_bulk_create_json_returns_stored_exclusions() {
    let server = Server::new();
    let exclusions = json!([
        {"tmdbId": 603, "movieTitle": "The Matrix", "movieYear": 1999},
        {"tmdbId": 604, "movieTitle": "The Matrix Reloaded", "movieYear": 2003}
    ]);
    let response = json!([{"id":9,"movieTitle":"Stored Matrix","tmdbId":603},{"id":4,"movieTitle":"Stored Reloaded","tmdbId":604}]);
    server
        .mock(Method::POST, "/api/v3/exclusions/bulk")
        .body(&exclusions)
        .times(1)
        .reply(Canned::status(200).with_json(&response));
    radarr(&server)
        .args([
            "--output",
            "json",
            "exclusions",
            "bulk-create",
            "--file",
            "-",
        ])
        .write_stdin(exclusions.to_string())
        .assert()
        .success()
        .stdout(predicates::function::function(move |stdout: &str| {
            serde_json::from_str::<Value>(stdout).is_ok_and(|value| value == response)
        }));
    server.verify();
}

#[test]
fn blocklist_clear_json_counts_cleared_entries() {
    let server = Server::new();
    mock_json(
        &server,
        "/api/v3/blocklist",
        &json!({
            "page": 1,
            "pageSize": 250,
            "totalRecords": 3,
            "records": [{"id": 11}, {"id": 12}, {"id": 13}]
        }),
    );
    server
        .mock(Method::DELETE, "/api/v3/blocklist/bulk")
        .body(&json!({"ids": [11, 12, 13]}))
        .times(1)
        .reply(Canned::status(200));
    radarr(&server)
        .args(["--output", "json", "-y", "blocklist", "clear"])
        .assert()
        .success()
        .stdout("{\n  \"operation\": \"clear\",\n  \"count\": 3,\n  \"queued\": false\n}\n");
    server.verify();
}

#[test]
fn download_clients_test_all_json_matches_mcp_shape() {
    let server = Server::new();
    server.mock(Method::POST, "/api/v3/downloadclient/testall").times(1).reply(Canned::status(400).with_json(&json!([
            {"id": 1, "isValid": true, "validationFailures": []},
            {"id": 2, "isValid": false, "validationFailures": [
                {"propertyName": "Host", "errorMessage": "Unable to connect to qBittorrent", "severity": "error"}
            ]}
        ])));
    mock_json(
        &server,
        "/api/v3/downloadclient",
        &json!([
            {"id": 1, "name": "SABnzbd"},
            {"id": 2, "name": "qBittorrent"}
        ]),
    );
    let output = radarr(&server)
        .args(["--output", "json", "download-clients", "test-all"])
        .assert()
        .code(3)
        .stderr("radarr: 1 of 2 download client tests failed\n")
        .get_output()
        .stdout
        .clone();
    let printed: Value = serde_json::from_slice(&output).expect("JSON stdout");
    assert_eq!(
        printed,
        json!([
            {"id": 1, "name": "SABnzbd", "isValid": true, "validationFailures": []},
            {"id": 2, "name": "qBittorrent", "isValid": false, "validationFailures": [
                {
                    "propertyName": "Host",
                    "errorMessage": "Unable to connect to qBittorrent",
                    "severity": "error",
                    "isWarning": false
                }
            ]}
        ])
    );
    server.verify();
}

#[test]
fn indexers_test_csv_prints_one_row_per_failure() {
    let server = Server::new();
    mock_json(
        &server,
        "/api/v3/indexer/3",
        &json!({"id": 3, "name": "NZBgeek", "implementation": "Newznab", "fields": []}),
    );
    server
        .mock(Method::POST, "/api/v3/indexer/test")
        .times(1)
        .reply(Canned::status(400).with_json(&json!([
            {"propertyName": "ApiKey", "errorMessage": "Invalid API Key", "severity": "error"}
        ])));
    radarr(&server)
        .args(["--output", "csv", "indexers", "test", "3"])
        .assert()
        .code(3)
        .stderr("radarr: the indexer failed its test\n")
        .stdout(
            "propertyName,errorMessage,severity,isWarning\n\
             ApiKey,Invalid API Key,error,false\n",
        );
    server.verify();
}

#[test]
fn queue_delete_csv_prints_one_queue_item_row_per_id() {
    let server = Server::new();
    server
        .mock(Method::DELETE, "/api/v3/queue/bulk")
        .body(&json!({"ids": [3, 4]}))
        .times(1)
        .reply(Canned::status(200));
    radarr(&server)
        .args(["--output", "csv", "-y", "queue", "delete", "--ids", "3,4"])
        .assert()
        .success()
        .stdout(
            "Operation,Queue Item ID,Count,Queued\n\
             delete,3,2,false\n\
             delete,4,2,false\n",
        );
    server.verify();
}

#[test]
fn custom_formats_delete_table_prints_receipt_table_not_json() {
    let server = Server::new();
    server
        .mock(Method::DELETE, "/api/v3/customformat/2")
        .times(1)
        .reply(Canned::status(200));
    let stdout = stdout_of(radarr(&server).args(["-y", "custom-formats", "delete", "2"]));
    assert!(!stdout.contains('{'), "table mode printed JSON: {stdout}");
    assert_eq!(
        stdout,
        "+-----------+------------------+-------+--------+\n\
         | Operation | Custom Format ID | Count | Queued |\n\
         +===============================================+\n\
         | delete    | 2                | 1     | No     |\n\
         +-----------+------------------+-------+--------+\n"
    );
    server.verify();
}

#[test]
fn indexers_test_json_prints_invalid_result_with_failure() {
    let server = Server::new();
    mock_json(
        &server,
        "/api/v3/indexer/1",
        &json!({"id": 1, "name": "NZBgeek", "implementation": "Newznab", "fields": []}),
    );
    server
        .mock(Method::POST, "/api/v3/indexer/test")
        .times(1)
        .reply(Canned::status(400).with_json(&json!([
            {"propertyName": "ApiKey", "errorMessage": "Invalid API Key", "severity": "error"}
        ])));
    radarr(&server)
        .args(["--output", "json", "indexers", "test", "1"])
        .assert()
        .code(3)
        .stderr("radarr: the indexer failed its test\n")
        .stdout(
            "{\n  \"isValid\": false,\n  \"validationFailures\": [\n    {\n      \
             \"errorMessage\": \"Invalid API Key\",\n      \"isWarning\": false,\n      \
             \"propertyName\": \"ApiKey\",\n      \"severity\": \"error\"\n    }\n  ]\n}\n",
        );
    server.verify();
}

#[test]
fn download_clients_test_all_all_valid_exits_zero() {
    let server = Server::new();
    server
        .mock(Method::POST, "/api/v3/downloadclient/testall")
        .times(1)
        .reply(Canned::status(200).with_json(&json!([
            {"id": 1, "isValid": true, "validationFailures": []},
            {"id": 2, "isValid": true, "validationFailures": []}
        ])));
    mock_json(
        &server,
        "/api/v3/downloadclient",
        &json!([
            {"id": 1, "name": "SABnzbd"},
            {"id": 2, "name": "qBittorrent"}
        ]),
    );
    radarr(&server)
        .args(["--output", "csv", "download-clients", "test-all"])
        .assert()
        .success()
        .stderr("")
        .stdout(
            "id,name,isValid\n\
             1,SABnzbd,true\n\
             2,qBittorrent,true\n",
        );
    server.verify();
}

#[test]
fn download_clients_test_all_csv_prints_raw_bools() {
    let server = Server::new();
    server.mock(Method::POST, "/api/v3/downloadclient/testall").times(1).reply(Canned::status(400).with_json(&json!([
            {"id": 1, "isValid": true, "validationFailures": []},
            {"id": 2, "isValid": false, "validationFailures": [
                {"propertyName": "Host", "errorMessage": "Unable to connect to qBittorrent", "severity": "error"}
            ]}
        ])));
    mock_json(
        &server,
        "/api/v3/downloadclient",
        &json!([
            {"id": 1, "name": "SABnzbd"},
            {"id": 2, "name": "qBittorrent"}
        ]),
    );
    radarr(&server)
        .args(["--output", "csv", "download-clients", "test-all"])
        .assert()
        .code(3)
        .stderr("radarr: 1 of 2 download client tests failed\n")
        .stdout(
            "id,name,isValid\n\
             1,SABnzbd,true\n\
             2,qBittorrent,false\n",
        );
    server.verify();
}

#[test]
fn releases_grab_json_prints_a_receipt_keyed_by_the_guid() {
    let server = Server::new();
    let grab = json!({"guid": "https://nzb.example/details/abc123", "indexerId": 9});
    server
        .mock(Method::POST, "/api/v3/release")
        .body(&grab)
        .times(1)
        .reply(Canned::status(200).with_json(&grab));
    radarr(&server)
        .args([
            "--output",
            "json",
            "releases",
            "grab",
            "--guid",
            "https://nzb.example/details/abc123",
            "--indexer-id",
            "9",
        ])
        .assert()
        .success()
        .stdout(
            "{\n  \"operation\": \"grab\",\n  \"releaseGuids\": [\n    \"https://nzb.example/details/abc123\"\n  ],\n  \"count\": 1,\n  \"queued\": false\n}\n",
        );
    server.verify();
}

#[test]
fn releases_grab_csv_prints_the_receipt_row() {
    let server = Server::new();
    let grab = json!({"guid": "https://nzb.example/details/abc123", "indexerId": 9});
    server
        .mock(Method::POST, "/api/v3/release")
        .body(&grab)
        .times(1)
        .reply(Canned::status(200).with_json(&grab));
    radarr(&server)
        .args([
            "--output",
            "csv",
            "releases",
            "grab",
            "--guid",
            "https://nzb.example/details/abc123",
            "--indexer-id",
            "9",
        ])
        .assert()
        .success()
        .stdout(
            "Operation,Release GUID,Count,Queued\n\
             grab,https://nzb.example/details/abc123,1,false\n",
        );
    server.verify();
}

#[test]
fn collections_bulk_edit_json_returns_updated_collections() {
    let server = Server::new();
    let bulk_update_body = json!({"collectionIds": [3, 5], "monitored": true});
    let response =
        json!([{"id":5,"title":"Zulu","monitored":true},{"id":3,"title":"Alpha","monitored":true}]);
    server
        .mock(Method::PUT, "/api/v3/collection")
        .body(&bulk_update_body)
        .times(1)
        .reply(Canned::status(200).with_json(&response));
    radarr(&server)
        .args([
            "--output",
            "json",
            "collections",
            "bulk-edit",
            "--ids",
            "3,5",
            "--monitored",
            "true",
        ])
        .assert()
        .success()
        .stdout(predicates::function::function(move |stdout: &str| {
            serde_json::from_str::<Value>(stdout).is_ok_and(|value| value == response)
        }));
    server.verify();
}

#[test]
fn import_list_movies_create_json_returns_added_movies() {
    let server = Server::new();
    let movies = json!([
        {"tmdbId": 603, "title": "The Matrix", "year": 1999},
        {"tmdbId": 604, "title": "The Matrix Reloaded", "year": 2003}
    ]);
    let response = json!([{"id":9,"title":"The Matrix","tmdbId":603},{"id":4,"title":"The Matrix Reloaded","tmdbId":604}]);
    server
        .mock(Method::POST, "/api/v3/importlist/movie")
        .body(&movies)
        .times(1)
        .reply(Canned::status(200).with_json(&response));
    radarr(&server)
        .args([
            "--output",
            "json",
            "import-list-movies",
            "create",
            "--file",
            "-",
        ])
        .write_stdin(movies.to_string())
        .assert()
        .success()
        .stdout(predicates::function::function(move |stdout: &str| {
            serde_json::from_str::<Value>(stdout).is_ok_and(|value| value == response)
        }));
    server.verify();
}

#[test]
fn quality_definitions_bulk_edit_json_returns_put_body_without_get() {
    let server = Server::new();
    let definitions = json!([{"id":1,"minSize":1.0}]);
    let response = json!([
        {"id":7,"title":"Bluray-1080p","minSize":5.0},
        {"id":1,"title":"SDTV","minSize":1.0}
    ]);
    server
        .mock(Method::PUT, "/api/v3/qualitydefinition/update")
        .body(&definitions)
        .times(1)
        .reply(Canned::status(200).with_json(&response));
    radarr(&server)
        .args([
            "--output",
            "json",
            "quality-definitions",
            "bulk-edit",
            "--file",
            "-",
        ])
        .write_stdin(definitions.to_string())
        .assert()
        .success()
        .stdout(predicates::function::function(move |stdout: &str| {
            serde_json::from_str::<Value>(stdout).is_ok_and(|value| value == response)
        }));
    let requests = server.requests();
    assert_eq!(requests.len(), 1, "only the PUT should be sent");
    assert_eq!(requests[0].method(), Method::PUT);
    server.verify();
}

#[test]
fn exclusions_bulk_create_table_renders_server_fields() {
    let server = Server::new();
    server
        .mock(Method::POST, "/api/v3/exclusions/bulk")
        .body(&json!([{"tmdbId":603}]))
        .times(1)
        .reply(Canned::status(200).with_json(&json!([
            {"id":9,"tmdbId":603,"movieTitle":"Server-only title","movieYear":1999}
        ])));
    radarr(&server)
        .args([
            "--output",
            "table",
            "exclusions",
            "bulk-create",
            "--file",
            "-",
        ])
        .write_stdin(r#"[{"tmdbId":603}]"#)
        .assert()
        .success()
        .stdout(predicates::str::contains("Server-only title"));
    server.verify();
}

/// A secret no rendered provider output may contain.
const PROVIDER_SECRET: &str = "provider-secret-marker-7f3a";

/// An indexer whose `apiKey`-privacy field holds [`PROVIDER_SECRET`].
fn indexer_with_secret() -> Value {
    json!({
        "id": 7,
        "name": "Nzbgeek",
        "implementation": "Newznab",
        "configContract": "NewznabSettings",
        "protocol": "usenet",
        "priority": 25,
        "enableRss": true,
        "fields": [
            {"order": 0, "name": "baseUrl", "label": "URL", "privacy": "normal", "value": "https://api.nzbgeek.example"},
            {"order": 1, "name": "apiKey", "label": "API Key", "privacy": "apiKey", "value": PROVIDER_SECRET}
        ]
    })
}

/// A download client whose `password`-privacy field holds [`PROVIDER_SECRET`].
fn download_client_with_secret() -> Value {
    json!({
        "id": 2,
        "name": "SABnzbd",
        "implementation": "Sabnzbd",
        "configContract": "SabnzbdSettings",
        "protocol": "usenet",
        "priority": 1,
        "enable": true,
        "fields": [
            {"order": 0, "name": "host", "label": "Host", "privacy": "normal", "value": "sab.example"},
            {"order": 1, "name": "password", "label": "Password", "privacy": "password", "value": PROVIDER_SECRET}
        ]
    })
}

/// An import list whose `apiKey`-privacy field holds [`PROVIDER_SECRET`].
fn import_list_with_secret() -> Value {
    json!({
        "id": 3,
        "name": "Popular",
        "implementation": "TraktPopularImport",
        "configContract": "TraktPopularSettings",
        "enabled": false,
        "enableAuto": true,
        "qualityProfileId": 4,
        "fields": [
            {"order": 0, "name": "authUser", "label": "Auth User", "privacy": "normal", "value": "visible-auth-user"},
            {"order": 1, "name": "accessToken", "label": "Access Token", "privacy": "apiKey", "value": PROVIDER_SECRET}
        ]
    })
}

/// `resource` with field `name` set to `value`.
fn with_field_value(mut resource: Value, name: &str, value: &str) -> Value {
    let fields = resource.get_mut("fields").and_then(Value::as_array_mut);
    for field in fields.into_iter().flatten() {
        if field.get("name").and_then(Value::as_str) == Some(name)
            && let Some(object) = field.as_object_mut()
        {
            object.insert("value".to_string(), json!(value));
        }
    }
    resource
}

/// Asserts a provider written as `format` never shows [`PROVIDER_SECRET`];
/// JSON, which shows every field, shows the mask and `visible`, and the
/// table card shows the provider's `name`.
fn assert_masked_in(format: &str, stdout: &str, visible: &str, name: &str) {
    if format == "json" {
        assert_masked(stdout, visible);
    } else {
        assert!(!stdout.contains(PROVIDER_SECRET), "leaked: {stdout}");
        assert!(stdout.contains(name), "name missing: {stdout}");
    }
}

/// Asserts `stdout` masks [`PROVIDER_SECRET`] and still shows `visible`.
fn assert_masked(stdout: &str, visible: &str) {
    assert!(!stdout.contains(PROVIDER_SECRET), "leaked: {stdout}");
    assert!(stdout.contains("********"), "not masked: {stdout}");
    assert!(stdout.contains(visible), "visible field missing: {stdout}");
}

#[test]
fn indexers_create_malformed_stdin_fails_before_any_request() {
    let server = Server::new();
    server.mock_any().times(0).reply(Canned::status(500));

    radarr(&server)
        .args(["indexers", "create", "--file", "-"])
        .write_stdin(r#"{"name": "Broken", "fields": ["#)
        .assert()
        .failure()
        .stderr("radarr: the JSON body does not have the expected shape (line 1, column 30)\n");
    server.verify();
}

#[test]
fn indexers_create_with_masked_secret_is_rejected_before_any_request() {
    let server = Server::new();
    server.mock_any().times(0).reply(Canned::status(500));

    // `get -o json` output resubmitted as a create still holds the mask.
    let masked = with_field_value(indexer_with_secret(), "apiKey", "********");
    radarr(&server)
        .args(["indexers", "create", "--file", "-"])
        .write_stdin(masked.to_string())
        .assert()
        .failure()
        .stderr(
            predicates::str::contains("cannot create indexer").and(predicates::str::contains(
                "a masked value cannot be created",
            )),
        );
    server.verify();
}

/// One provider kind's create/update routes, fixture and secret field.
struct ProviderCase {
    noun: &'static str,
    name: &'static str,
    route: &'static str,
    id: i64,
    fixture: fn() -> Value,
    secret_field: &'static str,
    visible: &'static str,
}

const WRITE_CASES: [ProviderCase; 2] = [
    ProviderCase {
        noun: "indexers",
        name: "Nzbgeek",
        route: "/api/v3/indexer",
        id: 7,
        fixture: indexer_with_secret,
        secret_field: "apiKey",
        visible: "https://api.nzbgeek.example",
    },
    ProviderCase {
        noun: "download-clients",
        name: "SABnzbd",
        route: "/api/v3/downloadclient",
        id: 2,
        fixture: download_client_with_secret,
        secret_field: "password",
        visible: "sab.example",
    },
];

#[test]
fn provider_create_force_save_masks_the_returned_secret_in_table_and_json() {
    for case in &WRITE_CASES {
        for format in ["table", "json"] {
            let server = Server::new();
            server
                .mock(Method::POST, case.route)
                .query("forceSave", "true")
                .partial_body(&json!({
                    "fields": [{}, {"name": case.secret_field, "value": PROVIDER_SECRET}]
                }))
                .times(1)
                .reply(Canned::status(201).with_json(&(case.fixture)()));

            // A filled-in schema template: real secret, no id.
            let mut template = (case.fixture)();
            if let Some(object) = template.as_object_mut() {
                object.remove("id");
            }
            let stdout = stdout_of(
                radarr(&server)
                    .args([
                        "--output",
                        format,
                        case.noun,
                        "create",
                        "--file",
                        "-",
                        "--force-save",
                    ])
                    .write_stdin(template.to_string()),
            );
            assert_masked_in(format, &stdout, case.visible, case.name);
            server.verify();
        }
    }
}

#[test]
fn provider_update_sends_the_mask_and_masks_the_returned_secret_in_table_and_json() {
    for case in &WRITE_CASES {
        for format in ["table", "json"] {
            let server = Server::new();
            // The stored provider, read to check the kept mask; Radarr masks
            // the secret on every read.
            server
                .mock(Method::GET, format!("{}/{}", case.route, case.id))
                .times(1)
                .reply(Canned::status(200).with_json(&with_field_value(
                    (case.fixture)(),
                    case.secret_field,
                    "********",
                )));
            // Radarr restores the stored secret and returns it in full.
            server
                .mock(Method::PUT, format!("{}/{}", case.route, case.id))
                .no_query("forceSave")
                .partial_body(&json!({
                    "id": case.id,
                    "fields": [{}, {"name": case.secret_field, "value": "********"}]
                }))
                .times(1)
                .reply(Canned::status(202).with_json(&(case.fixture)()));

            // Edited `get -o json` output: the secret is still the mask.
            let edited = with_field_value((case.fixture)(), case.secret_field, "********");
            let stdout = stdout_of(
                radarr(&server)
                    .args([
                        "--output",
                        format,
                        case.noun,
                        "update",
                        &case.id.to_string(),
                        "--file",
                        "-",
                    ])
                    .write_stdin(edited.to_string()),
            );
            assert_masked_in(format, &stdout, case.visible, case.name);
            server.verify();
        }
    }
}

/// A notification whose `apiKey`-privacy field holds [`PROVIDER_SECRET`].
fn notification_with_secret() -> Value {
    json!({
        "id": 4,
        "name": "Pushover",
        "implementation": "Pushover",
        "configContract": "PushoverSettings",
        "fields": [
            {"order": 0, "name": "userKey", "label": "User Key", "privacy": "normal", "value": "visible-user-key"},
            {"order": 1, "name": "apiKey", "label": "API Key", "privacy": "apiKey", "value": PROVIDER_SECRET}
        ]
    })
}

/// A metadata consumer whose `apiKey`-privacy field holds [`PROVIDER_SECRET`].
fn metadata_with_secret() -> Value {
    json!({
        "id": 5,
        "name": "Kodi (XBMC) / Emby",
        "implementation": "XbmcMetadata",
        "configContract": "XbmcMetadataSettings",
        "enable": true,
        "fields": [
            {"order": 0, "name": "movieMetadata", "label": "Movie Metadata", "privacy": "normal", "value": "visible-metadata"},
            {"order": 1, "name": "apiKey", "label": "API Key", "privacy": "apiKey", "value": PROVIDER_SECRET}
        ]
    })
}

#[test]
fn notifications_and_metadata_create_and_update_call_their_routes() {
    let notification = notification_with_secret();
    let metadata = metadata_with_secret();
    for (noun, route, id, fixture, visible) in [
        (
            "notifications",
            "/api/v3/notification",
            4,
            notification,
            "visible-user-key",
        ),
        (
            "metadata",
            "/api/v3/metadata",
            5,
            metadata,
            "visible-metadata",
        ),
    ] {
        let server = Server::new();
        server
            .mock(Method::POST, route)
            .times(1)
            .reply(Canned::status(201).with_json(&fixture));
        // The stored provider, read to check the kept mask; Radarr masks the
        // secret on every read.
        server
            .mock(Method::GET, format!("{route}/{id}"))
            .times(1)
            .reply(Canned::status(200).with_json(&with_field_value(
                fixture.clone(),
                "apiKey",
                "********",
            )));
        server
            .mock(Method::PUT, format!("{route}/{id}"))
            .query("forceSave", "true")
            .times(1)
            .reply(Canned::status(202).with_json(&fixture));

        let stdout = stdout_of(
            radarr(&server)
                .args(["--output", "json", noun, "create", "--file", "-"])
                .write_stdin(fixture.to_string()),
        );
        assert_masked(&stdout, visible);
        let edited = with_field_value(fixture, "apiKey", "********");
        let updated = stdout_of(
            radarr(&server)
                .args([
                    "--output",
                    "json",
                    noun,
                    "update",
                    &id.to_string(),
                    "--file",
                    "-",
                    "--force-save",
                ])
                .write_stdin(edited.to_string()),
        );
        assert_masked(&updated, visible);
        server.verify();
    }
}

#[test]
fn indexers_bulk_edit_maps_every_flag_to_its_body_field_and_masks_the_result() {
    let server = Server::new();
    server
        .mock(Method::PUT, "/api/v3/indexer/bulk")
        .body(&json!({
            "ids": [1, 2],
            "tags": [3, 5],
            "applyTags": "add",
            "enableRss": true,
            "enableAutomaticSearch": false,
            "enableInteractiveSearch": true,
            "priority": 7
        }))
        .times(1)
        .reply(Canned::status(202).with_json(&json!([indexer_with_secret()])));

    let stdout = stdout_of(radarr(&server).args([
        "--output",
        "json",
        "indexers",
        "bulk-edit",
        "--ids",
        "1,2",
        "--enable-rss",
        "true",
        "--enable-automatic-search",
        "false",
        "--enable-interactive-search",
        "true",
        "--priority",
        "7",
        "--tags",
        "3,5",
        "--apply-tags",
        "add",
    ]));
    assert_masked(&stdout, "https://api.nzbgeek.example");
    server.verify();
}

#[test]
fn download_clients_bulk_edit_maps_every_flag_to_its_body_field_and_masks_the_result() {
    let server = Server::new();
    server
        .mock(Method::PUT, "/api/v3/downloadclient/bulk")
        .body(&json!({
            "ids": [4, 6],
            "tags": [2],
            "applyTags": "replace",
            "enable": false,
            "priority": 9,
            "removeCompletedDownloads": true,
            "removeFailedDownloads": false
        }))
        .times(1)
        .reply(Canned::status(202).with_json(&json!([download_client_with_secret()])));

    let stdout = stdout_of(radarr(&server).args([
        "--output",
        "json",
        "download-clients",
        "bulk-edit",
        "--ids",
        "4,6",
        "--enable",
        "false",
        "--priority",
        "9",
        "--remove-completed-downloads",
        "true",
        "--remove-failed-downloads",
        "false",
        "--tags",
        "2",
        "--apply-tags",
        "replace",
    ]));
    assert_masked(&stdout, "sab.example");
    server.verify();
}

#[test]
fn import_lists_bulk_edit_maps_every_flag_to_its_body_field_and_masks_the_result() {
    let server = Server::new();
    server
        .mock(Method::PUT, "/api/v3/importlist/bulk")
        .body(&json!({
            "ids": [3, 5],
            "tags": [2, 7],
            "applyTags": "remove",
            "enabled": true,
            "enableAuto": false,
            "rootFolderPath": "/movies",
            "qualityProfileId": 4,
            "minimumAvailability": "inCinemas"
        }))
        .times(1)
        .reply(Canned::status(202).with_json(&json!([import_list_with_secret()])));

    let stdout = stdout_of(radarr(&server).args([
        "--output",
        "json",
        "import-lists",
        "bulk-edit",
        "--ids",
        "3,5",
        "--enable",
        "true",
        "--enable-auto",
        "false",
        "--root-folder-path",
        "/movies",
        "--quality-profile-id",
        "4",
        "--minimum-availability",
        "inCinemas",
        "--tags",
        "2,7",
        "--apply-tags",
        "remove",
    ]));
    assert_masked(&stdout, "visible-auth-user");
    server.verify();
}

#[test]
fn indexers_bulk_edit_without_tag_sends_no_tags_or_apply_tags() {
    let server = Server::new();
    server
        .mock(Method::PUT, "/api/v3/indexer/bulk")
        .body(&json!({
            "ids": [1],
            "priority": 7
        }))
        .times(1)
        .reply(Canned::status(202).with_json(&json!([indexer_with_secret()])));

    let stdout = stdout_of(radarr(&server).args([
        "--output",
        "json",
        "indexers",
        "bulk-edit",
        "--ids",
        "1",
        "--priority",
        "7",
    ]));
    assert_masked(&stdout, "https://api.nzbgeek.example");
    server.verify();
}

#[test]
fn download_clients_bulk_edit_without_tag_sends_no_tags_or_apply_tags() {
    let server = Server::new();
    server
        .mock(Method::PUT, "/api/v3/downloadclient/bulk")
        .body(&json!({
            "ids": [4],
            "enable": false
        }))
        .times(1)
        .reply(Canned::status(202).with_json(&json!([download_client_with_secret()])));

    let stdout = stdout_of(radarr(&server).args([
        "--output",
        "json",
        "download-clients",
        "bulk-edit",
        "--ids",
        "4",
        "--enable",
        "false",
    ]));
    assert_masked(&stdout, "sab.example");
    server.verify();
}

#[test]
fn import_lists_bulk_edit_without_tag_sends_no_tags_or_apply_tags() {
    let server = Server::new();
    server
        .mock(Method::PUT, "/api/v3/importlist/bulk")
        .body(&json!({
            "ids": [3],
            "enabled": true
        }))
        .times(1)
        .reply(Canned::status(202).with_json(&json!([import_list_with_secret()])));

    let stdout = stdout_of(radarr(&server).args([
        "--output",
        "json",
        "import-lists",
        "bulk-edit",
        "--ids",
        "3",
        "--enable",
        "true",
    ]));
    assert_masked(&stdout, "visible-auth-user");
    server.verify();
}

#[test]
fn provider_bulk_delete_sends_ids_and_prints_a_bulk_delete_receipt() {
    for (noun, route, key) in [
        ("indexers", "/api/v3/indexer/bulk", "indexerIds"),
        (
            "download-clients",
            "/api/v3/downloadclient/bulk",
            "downloadClientIds",
        ),
        ("import-lists", "/api/v3/importlist/bulk", "importListIds"),
    ] {
        let server = Server::new();
        server
            .mock(Method::DELETE, route)
            .body(&json!({"ids": [3, 4]}))
            .times(1)
            .reply(Canned::status(200));

        let stdout = stdout_of(radarr(&server).args([
            "--output",
            "json",
            "-y",
            noun,
            "bulk-delete",
            "--ids",
            "3,4",
        ]));
        let receipt: Value = serde_json::from_str(&stdout).unwrap_or_default();
        assert_eq!(receipt["operation"], "bulk-delete", "{noun}: {stdout}");
        assert_eq!(receipt[key], json!([3, 4]), "{noun}: {stdout}");
        assert_eq!(receipt["count"], 2, "{noun}: {stdout}");
        server.verify();
    }
}

#[test]
fn root_folders_create_sends_the_path() {
    let server = Server::new();
    server
        .mock(Method::POST, "/api/v3/rootfolder")
        .partial_body(&json!({"path": "/movies"}))
        .times(1)
        .reply(Canned::status(201).with_json(&json!({"id": 3, "path": "/movies"})));
    let table = stdout_of(radarr(&server).args(["root-folders", "create", "/movies"]));
    assert!(table.contains("/movies"), "{table}");
    server.verify();
}

/// An in-memory Radarr that also checks the requests each queued response
/// expects, when [`verify`](Self::verify) runs.
struct Server {
    radarr: Radarr,
    expected: RefCell<Vec<Expected>>,
}

/// What the requests for one queued response must look like.
#[derive(Debug, Default)]
struct Expected {
    method: Option<Method>,
    path: Option<String>,
    query: Vec<(String, String)>,
    no_query: Vec<String>,
    body: Option<Value>,
    partial_body: Option<Value>,
    times: Option<usize>,
}

impl Expected {
    fn targets(&self, request: &RequestSpec) -> bool {
        self.method
            .as_ref()
            .is_none_or(|method| request.method() == method)
            && self
                .path
                .as_ref()
                .is_none_or(|path| request.path() == *path)
    }

    fn matches(&self, request: &RequestSpec) -> bool {
        self.targets(request)
            && self.query.iter().all(|pair| request.query().contains(pair))
            && self
                .no_query
                .iter()
                .all(|key| request.query().iter().all(|(sent, _)| sent != key))
            && self
                .body
                .as_ref()
                .is_none_or(|body| request.body() == Some(body))
            && self
                .partial_body
                .as_ref()
                .is_none_or(|body| request.body().is_some_and(|sent| contains(sent, body)))
    }

    const fn checks_requests(&self) -> bool {
        !self.query.is_empty()
            || !self.no_query.is_empty()
            || self.body.is_some()
            || self.partial_body.is_some()
    }
}

/// True when `actual` holds every key of `expected`, recursively, and every
/// element of an expected array at the same position.
fn contains(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Object(actual), Value::Object(expected)) => expected
            .iter()
            .all(|(key, value)| actual.get(key).is_some_and(|sent| contains(sent, value))),
        (Value::Array(actual), Value::Array(expected)) => {
            actual.len() >= expected.len()
                && actual
                    .iter()
                    .zip(expected)
                    .all(|(sent, value)| contains(sent, value))
        }
        _ => actual == expected,
    }
}

/// One response being queued, with the requests it expects.
struct Mock<'a> {
    server: &'a Server,
    expected: Expected,
}

impl Mock<'_> {
    fn query(mut self, key: &str, value: &str) -> Self {
        self.expected.query.push((key.to_owned(), value.to_owned()));
        self
    }

    fn no_query(mut self, key: &str) -> Self {
        self.expected.no_query.push(key.to_owned());
        self
    }

    fn body(mut self, body: &Value) -> Self {
        self.expected.body = Some(body.clone());
        self
    }

    fn partial_body(mut self, body: &Value) -> Self {
        self.expected.partial_body = Some(body.clone());
        self
    }

    const fn times(mut self, times: usize) -> Self {
        self.expected.times = Some(times);
        self
    }

    fn reply(self, response: Canned) {
        let server = self.server.radarr.server();
        match (&self.expected.method, &self.expected.path) {
            (Some(method), Some(path)) => {
                server.respond(method.clone(), path, response);
            }
            _ => {
                server.fallback(response);
            }
        }
        self.server.expected.borrow_mut().push(self.expected);
    }
}

impl Server {
    fn new() -> Self {
        Self {
            radarr: Radarr::new(),
            expected: RefCell::new(Vec::new()),
        }
    }

    /// Queues a response for `method` and the encoded `path`.
    fn mock(&self, method: Method, path: impl Into<String>) -> Mock<'_> {
        Mock {
            server: self,
            expected: Expected {
                method: Some(method),
                path: Some(path.into()),
                ..Expected::default()
            },
        }
    }

    /// Sets the response for every request with nothing queued.
    fn mock_any(&self) -> Mock<'_> {
        Mock {
            server: self,
            expected: Expected::default(),
        }
    }

    fn requests(&self) -> Vec<RequestSpec> {
        self.radarr.requests()
    }

    /// Asserts each queued response's request count, that a response which
    /// checks its requests got at least one match, and that no request to a
    /// queued method and path missed every check for it.
    #[track_caller]
    fn verify(&self) {
        let requests = self.requests();
        let expected = self.expected.borrow();
        for each in expected.iter() {
            let matched = requests
                .iter()
                .filter(|request| each.matches(request))
                .count();
            match each.times {
                Some(times) => assert_eq!(matched, times, "{each:?} in {requests:?}"),
                None if each.checks_requests() => {
                    assert!(matched > 0, "{each:?} matched nothing in {requests:?}");
                }
                None => {}
            }
        }
        for request in &requests {
            let targeted: Vec<&Expected> = expected
                .iter()
                .filter(|each| each.path.is_some() && each.targets(request))
                .collect();
            assert!(
                targeted.is_empty() || targeted.iter().any(|each| each.matches(request)),
                "{request:?} matches no expectation for its route: {targeted:?}"
            );
        }
    }
}

/// A `radarr` invocation run in-process, shaped like `assert_cmd::Command`.
struct Cmd<'a> {
    radarr: &'a Radarr,
    args: Vec<String>,
    stdin: String,
}

impl Cmd<'_> {
    fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.args
            .extend(args.into_iter().map(|arg| arg.as_ref().to_owned()));
        self
    }

    fn write_stdin(&mut self, stdin: impl Into<String>) -> &mut Self {
        self.stdin = stdin.into();
        self
    }

    fn output(&self) -> Output {
        let run = self.radarr.run_with_stdin(&self.args, &self.stdin);
        Output {
            status: exit_status(run.code),
            stdout: run.out.into_bytes(),
            stderr: run.err.into_bytes(),
        }
    }

    fn assert(&self) -> Assert {
        Assert::new(self.output())
    }
}

/// The wait status of a process that exited with `code`.
fn exit_status(code: ExitCode) -> ExitStatus {
    use std::os::unix::process::ExitStatusExt as _;
    let value = (0..=u8::MAX)
        .find(|value| ExitCode::from(*value) == code)
        .unwrap_or(u8::MAX);
    ExitStatus::from_raw(i32::from(value) << 8)
}
