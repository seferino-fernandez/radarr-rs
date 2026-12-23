//! CLI tests pinning the shared paging defaults and `calendar list --unmonitored` forwarding.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use crate::common::{Radarr, Run};
use crate::fixtures::fixture;

/// The query pairs of the only request `server` received, which went to `path`.
fn only_query(server: &Radarr, path: &str) -> Vec<(String, String)> {
    let sent: Vec<(Method, String)> = server
        .requests()
        .iter()
        .map(|request| (request.method().clone(), request.path()))
        .collect();
    assert_eq!(sent, [(Method::GET, path.to_owned())]);
    server
        .requests()
        .iter()
        .flat_map(|request| request.query().to_vec())
        .collect()
}

fn pair(key: &str, value: &str) -> (String, String) {
    (key.to_owned(), value.to_owned())
}

#[test]
fn paged_defaults_send_page_one_and_size_fifty_without_sort() {
    let server = Radarr::new();
    server.respond(
        Method::GET,
        "/api/v3/wanted/missing",
        Canned::json(&json!({"records": []})),
    );
    server.run(["wanted", "missing"]).success();
    let query = only_query(&server, "/api/v3/wanted/missing");
    assert_eq!(query, [pair("page", "1"), pair("pageSize", "50")]);
}

#[test]
fn history_defaults_to_the_newest_first() {
    let server = Radarr::new();
    server.respond(
        Method::GET,
        "/api/v3/history",
        Canned::json(&json!({"records": []})),
    );
    server.run(["history", "list"]).success();
    let query = only_query(&server, "/api/v3/history");
    assert_eq!(
        query,
        [
            pair("page", "1"),
            pair("pageSize", "50"),
            pair("sortKey", "date"),
            pair("sortDirection", "descending"),
        ]
    );
}

#[test]
fn calendar_unmonitored_flag_sends_unmonitored_true() {
    let server = Radarr::new();
    server.respond(Method::GET, "/api/v3/calendar", Canned::json(&json!([])));
    server
        .run([
            "calendar",
            "list",
            "--start",
            "2026-06-01",
            "--end",
            "2026-06-08",
            "--unmonitored",
        ])
        .success();
    let query = only_query(&server, "/api/v3/calendar");
    assert!(query.contains(&pair("unmonitored", "true")), "{query:?}");
}

#[test]
fn calendar_without_unmonitored_flag_leaves_it_to_radarr() {
    let server = Radarr::new();
    server.respond(Method::GET, "/api/v3/calendar", Canned::json(&json!([])));
    server
        .run([
            "calendar",
            "list",
            "--start",
            "2026-06-01",
            "--end",
            "2026-06-08",
        ])
        .success();
    let query = only_query(&server, "/api/v3/calendar");
    assert!(
        !query.iter().any(|(key, _)| key == "unmonitored"),
        "{query:?}"
    );
}

struct WholeList {
    args: &'static [&'static str],
    path: &'static str,
    fixture: &'static str,
}

const MOVIES: WholeList = WholeList {
    args: &["movies", "list"],
    path: "/api/v3/movie",
    fixture: "movie/minimal",
};
const HISTORY: WholeList = WholeList {
    args: &["history", "list", "--movie-id", "7"],
    path: "/api/v3/history/movie",
    fixture: "history/dune_imported",
};
const BLOCKLIST: WholeList = WholeList {
    args: &["blocklist", "list", "--movie-id", "7"],
    path: "/api/v3/blocklist/movie",
    fixture: "blocklist/dune_cam",
};

impl WholeList {
    fn records(&self, count: usize) -> Vec<Value> {
        let mut record = fixture(self.fixture);
        (1..=count)
            .map(|id| {
                if let Some(fields) = record.as_object_mut() {
                    fields.insert("id".to_owned(), json!(id));
                }
                record.clone()
            })
            .collect()
    }

    fn run(&self, format: &str, flags: &[&str], items: &[Value]) -> Run {
        let server = Radarr::new();
        server.respond(Method::GET, self.path, Canned::json(&json!(items)));
        server.run(
            ["-o", format]
                .into_iter()
                .chain(self.args.iter().copied())
                .chain(flags.iter().copied()),
        )
    }

    fn assert_whole(&self) {
        let items = self.records(51);
        let run = self.run("json", &[], &items);
        assert_eq!(
            serde_json::from_str::<Value>(run.success()).map_err(|error| error.to_string()),
            Ok(json!({"items": items, "count": 51}))
        );
        assert_eq!(run.err, "");
    }

    fn assert_explicit_paging(&self, items: &[Value]) {
        let (first_page, second_page) = items.split_at(2);
        for (flags, expected, note) in [
            (
                vec!["--page-size", "2"],
                json!({"items": first_page, "count": 2, "page": 1, "page_size": 2, "total_records": 3}),
                MORE_MOVIES,
            ),
            (
                vec!["--page", "2"],
                json!({"items": [], "count": 0, "page": 2, "page_size": 50, "total_records": 3}),
                "",
            ),
            (
                vec!["--page", "2", "--page-size", "2"],
                json!({"items": second_page, "count": 1, "page": 2, "page_size": 2, "total_records": 3}),
                "",
            ),
        ] {
            let run = self.run("json", &flags, items);
            assert_eq!(
                serde_json::from_str::<Value>(run.success()).map_err(|error| error.to_string()),
                Ok(expected)
            );
            assert_eq!(run.err, note);
        }
    }
}

const MORE_MOVIES: &str = "Showing 1-2 of 3; pass --page or --page-size for more.\n";

#[test]
fn movies_list_returns_all_51_records() {
    MOVIES.assert_whole();
}

#[test]
fn movie_history_returns_all_51_records() {
    HISTORY.assert_whole();
}

#[test]
fn movie_blocklist_returns_all_51_records() {
    BLOCKLIST.assert_whole();
}

#[test]
fn movies_list_pages_on_request() {
    MOVIES.assert_explicit_paging(fixture("movie_list/three_minimal").as_array().unwrap());
}

#[test]
fn movie_history_pages_on_request() {
    HISTORY.assert_explicit_paging(fixture("history_list/three_for_movie").as_array().unwrap());
}

#[test]
fn movie_blocklist_pages_on_request() {
    BLOCKLIST.assert_explicit_paging(
        fixture("blocklist_list/three_for_movie")
            .as_array()
            .unwrap(),
    );
}

#[test]
fn movies_list_rejects_invalid_paging_before_a_request() {
    let server = Radarr::new();
    for (flag, value) in [
        ("--page", "0"),
        ("--page-size", "0"),
        ("--page-size", "1001"),
    ] {
        assert_eq!(server.run(["movies", "list", flag, value]).status(), 2);
        assert_eq!(server.requests(), []);
    }
}

#[test]
fn blocklist_defaults_to_page_one_of_fifty() {
    let server = Radarr::new();
    server.respond(
        Method::GET,
        "/api/v3/blocklist",
        Canned::json(&fixture("blocklist_page/empty_first_page")),
    );
    server.run(["blocklist", "list"]).success();
    assert_eq!(
        only_query(&server, "/api/v3/blocklist"),
        [
            pair("page", "1"),
            pair("pageSize", "50"),
            pair("sortKey", "date"),
            pair("sortDirection", "descending"),
        ]
    );
}

#[test]
fn csv_reports_more_movies() {
    let run = MOVIES.run(
        "csv",
        &["--page-size", "2"],
        fixture("movie_list/three_minimal").as_array().unwrap(),
    );
    run.success();
    assert_eq!(run.err, MORE_MOVIES);
}

#[test]
fn table_shows_paging_only_in_the_footer() {
    let run = MOVIES.run(
        "table",
        &["--page-size", "2"],
        fixture("movie_list/three_minimal").as_array().unwrap(),
    );
    assert_eq!(
        run.success().lines().last(),
        Some("Showing 1-2 of 3 · page 1/2")
    );
    assert_eq!(run.err, "");
}

#[test]
fn exact_last_page_skips_the_note() {
    let run = MOVIES.run(
        "json",
        &["--page-size", "3"],
        fixture("movie_list/three_minimal").as_array().unwrap(),
    );
    run.success();
    assert_eq!(run.err, "");
}

fn history_page(items: &[Value]) -> Run {
    let server = Radarr::new();
    server.respond(
        Method::GET,
        "/api/v3/history",
        Canned::json(&json!({"page": 1, "pageSize": 50, "totalRecords": 120, "records": items})),
    );
    server.run(["-o", "json", "history", "list"])
}

#[test]
fn partial_history_page_reports_the_range_shown() {
    let run = history_page(&HISTORY.records(2));
    run.success();
    assert_eq!(
        run.err,
        "Showing 1-2 of 120; pass --page or --page-size for more.\n"
    );
}

#[test]
fn empty_history_page_skips_the_note() {
    let run = history_page(&[]);
    run.success();
    assert_eq!(run.err, "");
}

#[test]
fn movies_help_explains_whole_lists() {
    let run = Radarr::new().run(["movies", "list", "--help"]);
    assert!(run.success().contains("every record"), "{}", run.out);
}
