//! The queue, history, blocklist, wanted lists, calendar, releases, title
//! parsing and manual import.

use radarr_core::Method;
use serde_json::{Value, json};

use super::harness::{Case, get, list, page, render, variant};
use crate::common::Radarr;
use crate::fixtures::fixture;

fn queue() -> Vec<Case> {
    let mut cases = list(
        "queue list",
        &[],
        "/api/v3/queue",
        &json!([fixture("queue/dune_downloading")]),
        true,
    );
    cases.extend([
        get(
            "queue status",
            &[],
            "/api/v3/queue/status",
            &fixture("queue_status/errors_and_unknown_warnings"),
        ),
        Case::new("queue delete", "ok")
            .args(&["--ids", "2"])
            .ok(Method::DELETE, "/api/v3/queue/bulk"),
        Case::new("queue grab", "ok")
            .args(&["--ids", "2"])
            .ok(Method::POST, "/api/v3/queue/grab/bulk"),
    ]);
    cases
}

fn history() -> Vec<Case> {
    let items = json!([fixture("history/dune_imported")]);
    let mut cases = list("history list", &[], "/api/v3/history", &items, true);
    cases.extend(variant(
        "movie",
        list(
            "history list",
            &["--movie-id", "7"],
            "/api/v3/history/movie",
            &items,
            false,
        ),
    ));
    cases.push(
        Case::new("history retry", "ok")
            .args(&["31"])
            .ok(Method::POST, "/api/v3/history/failed/{id}"),
    );
    cases
}

/// The `DELETE /api/v3/blocklist/bulk` bodies `server` received.
fn bulk_bodies(server: &Radarr) -> Vec<Option<Value>> {
    server
        .requests()
        .iter()
        .filter(|request| {
            request.method() == Method::DELETE && request.path() == "/api/v3/blocklist/bulk"
        })
        .map(|request| request.body().cloned())
        .collect()
}

fn blocklist() -> Vec<Case> {
    let items = json!([fixture("blocklist/dune_cam")]);
    let mut cases = list("blocklist list", &[], "/api/v3/blocklist", &items, true);
    cases.extend(variant(
        "movie",
        list(
            "blocklist list",
            &["--movie-id", "7"],
            "/api/v3/blocklist/movie",
            &items,
            false,
        ),
    ));
    let two =
        json!({"page": 1, "pageSize": 250, "totalRecords": 2, "records": [{"id": 11}, {"id": 12}]});
    cases.extend([
        Case::new("blocklist delete", "ok")
            .args(&["3"])
            .ok(Method::DELETE, "/api/v3/blocklist/{id}"),
        Case::new("blocklist clear", "two")
            .json(Method::GET, "/api/v3/blocklist", &two)
            .ok(Method::DELETE, "/api/v3/blocklist/bulk")
            .check(|server| {
                assert_eq!(bulk_bodies(server), vec![Some(json!({"ids": [11, 12]})); 3]);
            }),
        Case::new("blocklist clear", "none")
            .json(Method::GET, "/api/v3/blocklist", &page(&json!([])))
            .check(|server| assert_eq!(bulk_bodies(server), [] as [Option<Value>; 0])),
    ]);
    cases
}

fn wanted_and_calendar() -> Vec<Case> {
    let movies = json!([fixture("movie/dune_part_two")]);
    let mut cases = list(
        "wanted missing",
        &[],
        "/api/v3/wanted/missing",
        &movies,
        true,
    );
    cases.extend(list(
        "wanted cutoff",
        &[],
        "/api/v3/wanted/cutoff",
        &movies,
        true,
    ));
    cases.extend(list(
        "calendar list",
        &["--start", "2024-02-01", "--end", "2024-05-01"],
        "/api/v3/calendar",
        &movies,
        false,
    ));
    cases
}

fn releases_and_parse() -> Vec<Case> {
    let mut cases = list(
        "releases search",
        &["--movie-id", "7"],
        "/api/v3/release",
        &json!([fixture("release/dune_rejected")]),
        false,
    );
    cases.extend([
        Case::new("releases grab", "ok")
            .args(&[
                "--guid",
                "https://nzb.example/details/abc123",
                "--indexer-id",
                "7",
            ])
            .json(
                Method::POST,
                "/api/v3/release",
                &json!({"guid": "https://nzb.example/details/abc123", "indexerId": 7}),
            ),
        get(
            "parse title",
            &["Dune.Part.Two.2024.1080p"],
            "/api/v3/parse",
            &json!({"title": "Dune.Part.Two.2024.1080p", "parsedMovieInfo": {
                "movieTitles": ["Dune Part Two"], "year": 2024, "releaseGroup": "GRP",
                "quality": {"quality": {"id": 7, "name": "Bluray-1080p"}}
            }, "movie": fixture("movie/dune_part_two")}),
        ),
    ]);
    cases
}

fn manual_import() -> Vec<Case> {
    let candidate = fixture("manual_import/heat_candidate");
    let mut cases = list(
        "manual-import list",
        &["--folder", "/downloads"],
        "/api/v3/manualimport",
        &json!([candidate]),
        false,
    );
    cases.extend([
        Case::new("manual-import reprocess", "ok")
            .args(&["--file", "-"])
            .stdin(&json!([candidate.clone()]))
            .json(
                Method::POST,
                "/api/v3/manualimport",
                &json!([fixture("manual_import_reprocess/heat_not_an_upgrade")]),
            ),
        Case::new("manual-import commit", "ok")
            .args(&["--file", "-", "--import-mode", "move"])
            .stdin(&json!([candidate]))
            .json(Method::POST, "/api/v3/command", &fixture("command/queued")),
    ]);
    cases
}

/// Every case of this area.
pub(super) fn cases() -> Vec<Case> {
    [
        queue(),
        history(),
        blocklist(),
        wanted_and_calendar(),
        releases_and_parse(),
        manual_import(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[test]
fn queue_renders() {
    render(queue());
}

#[test]
fn history_renders() {
    render(history());
}

#[test]
fn blocklist_renders() {
    render(blocklist());
}

#[test]
fn wanted_and_calendar_render() {
    render(wanted_and_calendar());
}

#[test]
fn releases_and_parse_render() {
    render(releases_and_parse());
}

#[test]
fn manual_import_renders() {
    render(manual_import());
}
