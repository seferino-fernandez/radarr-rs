//! The generated command tree end to end: groups, settings, paging and the
//! log level.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::json;

use crate::common::{Radarr, radarr};

fn empty_page() -> Canned {
    Canned::json(&json!({"page": 1, "pageSize": 50, "totalRecords": 0, "records": []}))
}

#[test]
fn a_bare_group_is_a_usage_error() {
    let radarr = Radarr::new();
    let run = radarr.run(["backups"]);

    let err = run.failure(2);
    assert!(err.contains("Usage: radarr backups"), "{err}");
    assert_eq!(radarr.requests(), []);
}

#[test]
fn settings_sections_read_the_server_config() {
    let radarr = Radarr::new();
    radarr.respond(
        Method::GET,
        "/api/v3/config/naming",
        Canned::json(&json!({"id": 1, "renameMovies": true})),
    );
    let run = radarr.run(["-o", "json", "settings", "naming", "get"]);

    assert!(run.success().contains("\"renameMovies\": true"), "{run:?}");
    let requests = radarr.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method(), Method::GET);
    assert_eq!(requests[0].path(), "/api/v3/config/naming");
}

#[test]
fn config_is_not_a_command_group() {
    let radarr = Radarr::new();
    let run = radarr.run(["config", "naming", "get"]);

    assert!(
        run.failure(2).contains("unrecognized subcommand 'config'"),
        "{run:?}"
    );
    assert_eq!(radarr.requests(), []);
}

#[test]
fn a_page_size_over_a_thousand_is_a_usage_error_before_any_request() {
    let radarr = Radarr::new();
    let run = radarr.run(["history", "list", "--page-size", "1001"]);

    assert!(run.failure(2).contains("--page-size"), "{run:?}");
    assert_eq!(radarr.requests(), []);
}

#[test]
fn an_omitted_page_size_asks_for_fifty() {
    let radarr = Radarr::new();
    radarr.respond(Method::GET, "/api/v3/history", empty_page());
    radarr.run(["history", "list"]).success();

    let requests = radarr.requests();
    assert_eq!(requests.len(), 1);
    let query = requests[0].query();
    assert!(
        query.contains(&("pageSize".to_owned(), "50".to_owned())),
        "{query:?}"
    );
    assert!(
        query.contains(&("page".to_owned(), "1".to_owned())),
        "{query:?}"
    );
}

#[test]
fn the_status_shortcut_runs_system_status() {
    let radarr = Radarr::new();
    radarr.respond(
        Method::GET,
        "/api/v3/system/status",
        Canned::json(&json!({"version": "5.0.0"})),
    );
    let out = radarr.run(["-o", "csv", "status"]);

    assert!(out.success().contains("5.0.0"), "{out:?}");
    assert_eq!(radarr.requests()[0].path(), "/api/v3/system/status");
}

#[test]
fn a_tabular_format_is_rejected_for_a_json_only_view_before_any_request() {
    let radarr = Radarr::new();
    let run = radarr.run(["-o", "csv", "auto-tagging", "schema"]);

    assert_eq!(
        run.failure(2),
        "radarr: `auto-tagging schema` cannot write --output csv; it supports json\n"
    );
    assert_eq!(radarr.requests(), []);
}

#[test]
fn a_failed_provider_test_exits_three_after_its_output() {
    let radarr = Radarr::new();
    radarr.respond(
        Method::GET,
        "/api/v3/indexer/{id}",
        Canned::json(&json!({"id": 7, "name": "x", "fields": []})),
    );
    radarr.respond(
        Method::POST,
        "/api/v3/indexer/test",
        Canned::status(400).with_json(&json!([
            {"propertyName": "BaseUrl", "errorMessage": "Unable to connect", "isWarning": false}
        ])),
    );
    let run = radarr.run(["-o", "csv", "indexers", "test", "7"]);

    assert_eq!(run.failure(3), "radarr: the indexer failed its test\n");
    assert!(run.out.contains("Unable to connect"), "{run:?}");
}

#[test]
fn a_health_error_exits_three() {
    let radarr = Radarr::new();
    radarr.respond(
        Method::GET,
        "/api/v3/health",
        Canned::json(&json!([
            {"source": "a", "type": "error", "message": "down"},
            {"source": "b", "type": "warning", "message": "slow"}
        ])),
    );
    let run = radarr.run(["system", "health"]);
    assert_eq!(run.failure(3), "radarr: health check reports 1 error\n");
}

#[test]
fn a_ping_with_an_error_status_exits_one_after_its_output() {
    let radarr = Radarr::new();
    radarr.respond(Method::GET, "/ping", Canned::status(503));
    let run = radarr.run(["-o", "csv", "system", "ping"]);

    assert_eq!(
        run.failure(1),
        "radarr: Radarr answered the ping with HTTP 503\n"
    );
    assert_eq!(run.out, "status,httpStatus\nerror,503\n");
}

#[test]
fn a_ping_without_an_answer_exits_one_after_its_output() {
    let run = radarr()
        .env("RADARR_API_KEY", "test-key")
        .args(["-o", "csv", "system", "ping"])
        .output();

    assert_eq!(run.status.code(), Some(1), "{run:?}");
    assert_eq!(run.stderr, b"radarr: Radarr did not answer the ping\n");
    assert_eq!(run.stdout, b"status,httpStatus\nunreachable,\n");
}

#[test]
fn a_queued_command_exits_four_after_its_output() {
    let radarr = Radarr::new();
    radarr.respond(
        Method::POST,
        "/api/v3/command",
        Canned::json(&json!({"id": 42, "name": "RssSync", "status": "queued"})),
    );
    let run = radarr.run(["-o", "csv", "commands", "rss-sync"]);

    assert_eq!(
        run.failure(4),
        "radarr: RssSync is queued as command 42; follow it with `radarr commands get 42`\n"
    );
    assert_eq!(
        run.out,
        "id,name,status,result,trigger,queued,ended,message\n42,RssSync,queued,,,,,\n"
    );
}

#[test]
fn a_json_body_is_read_from_stdin() {
    let radarr = Radarr::new();
    radarr.respond(
        Method::POST,
        "/api/v3/delayprofile",
        Canned::json(&json!({"id": 3, "order": 2})),
    );
    let run = radarr.run_with_stdin(
        ["-o", "json", "delay-profiles", "create", "--file", "-"],
        r#"{"order": 2}"#,
    );

    run.success();
    let body = radarr
        .requests()
        .last()
        .and_then(|request| request.body().cloned());
    assert_eq!(body, Some(json!({"order": 2})));
}

#[test]
fn an_unusable_json_body_is_a_usage_error_that_never_quotes_it() {
    let radarr = Radarr::new();
    let run = radarr.run_with_stdin(
        ["delay-profiles", "create", "--file", "-"],
        r#"{"order": "sentinel-secret"}"#,
    );

    let err = run.failure(2);
    assert!(!err.contains("sentinel-secret"), "{err}");
    assert_eq!(radarr.requests(), []);
}

#[test]
fn health_errors_are_counted_and_warnings_pass() {
    let radarr = Radarr::new();
    radarr.respond(
        Method::GET,
        "/api/v3/health",
        Canned::json(&json!([
            {"source": "a", "type": "error", "message": "down"},
            {"source": "b", "type": "error", "message": "down"}
        ])),
    );
    assert_eq!(
        radarr.run(["system", "health"]).failure(3),
        "radarr: health check reports 2 errors\n"
    );

    let warnings = Radarr::new();
    warnings.respond(
        Method::GET,
        "/api/v3/health",
        Canned::json(&json!([{"source": "b", "type": "warning", "message": "slow"}])),
    );
    warnings.run(["system", "health"]).success();
}

#[test]
fn testing_every_provider_counts_the_failed_ones() {
    let radarr = Radarr::new();
    radarr.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::json(&json!([
            {"id": 1, "isValid": true, "validationFailures": []},
            {"id": 2, "isValid": false, "validationFailures": []}
        ])),
    );
    radarr.respond(
        Method::GET,
        "/api/v3/downloadclient",
        Canned::json(&json!([])),
    );
    let run = radarr.run(["-o", "csv", "download-clients", "test-all"]);
    assert_eq!(
        run.failure(3),
        "radarr: 1 of 2 download client tests failed\n"
    );

    let passing = Radarr::new();
    passing.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::json(&json!([{"id": 1, "isValid": true, "validationFailures": []}])),
    );
    passing.respond(
        Method::GET,
        "/api/v3/downloadclient",
        Canned::json(&json!([])),
    );
    passing.run(["download-clients", "test-all"]).success();
}

#[test]
fn a_bulk_edit_without_a_setting_or_with_half_a_tag_change_is_refused() {
    let nothing = "name at least one setting to change";
    let half = "give tags and apply_tags together";
    let radarr = Radarr::new();
    for (group, flags, reason) in [
        ("movies", &[][..], nothing),
        ("movies", &["--move-files"], nothing),
        ("movies", &["--tags", "2"], half),
        (
            "movies",
            &["--monitored", "true", "--apply-tags", "add"],
            half,
        ),
        ("collections", &[], nothing),
    ] {
        let run = radarr.run_at_terminal([&[group, "bulk-edit", "--ids", "1"], flags].concat(), "");
        let err = run.failure(2);
        assert!(err.contains(reason), "{group} {flags:?}: {err}");
        assert!(!err.contains("[y/N]"), "{group} {flags:?}: {err}");
    }
    assert_eq!(radarr.requests(), []);
}

#[test]
fn a_command_over_many_ids_needs_at_least_one() {
    let radarr = Radarr::new();
    for (command, flag) in [
        (&["movies", "bulk-delete"][..], "--ids"),
        (&["movies", "bulk-edit", "--monitored", "true"], "--ids"),
        (&["movies", "rename-preview"], "--movie-ids"),
        (
            &["collections", "bulk-edit", "--monitored", "true"],
            "--ids",
        ),
        (&["custom-formats", "bulk-delete"], "--ids"),
        (&["indexers", "bulk-edit", "--priority", "1"], "--ids"),
        (&["commands", "search-movies"], "--movie-ids"),
    ] {
        for ids in [&[][..], &[flag, ""]] {
            let run = radarr.run_at_terminal([command, ids].concat(), "");
            let err = run.failure(2);
            assert!(err.contains(flag), "{command:?} {ids:?}: {err}");
            assert!(!err.contains("[y/N]"), "{command:?} {ids:?}: {err}");
        }
    }
    assert_eq!(radarr.requests(), []);
}

#[test]
fn an_empty_body_array_is_refused_before_any_request() {
    let radarr = Radarr::new();
    for command in [
        &["movies", "import"][..],
        &["import-list-movies", "create"],
        &["exclusions", "bulk-create"],
        &["manual-import", "reprocess"],
        &["movie-files", "bulk-edit"],
        &["quality-definitions", "bulk-edit"],
    ] {
        let run = radarr.run_with_stdin([command, &["--file", "-"]].concat(), "[]");
        let err = run.failure(2);
        assert!(
            err.contains("must be a non-empty JSON array"),
            "{command:?}: {err}"
        );
    }
    assert_eq!(radarr.requests(), []);
}
