//! CLI import-list preview and manual-import tests against Radarr-shaped
//! responses.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use crate::common::Radarr;
use crate::fixtures::fixture;

/// The method, path and body of every request `server` received.
fn sent(server: &Radarr) -> Vec<(Method, String, Option<Value>)> {
    server
        .requests()
        .iter()
        .map(|request| {
            (
                request.method().clone(),
                request.path(),
                request.body().cloned(),
            )
        })
        .collect()
}

fn suggestion() -> Value {
    json!({
        "id": 0,
        "title": "The Dark Knight",
        "sortTitle": "dark knight",
        "status": "released",
        "year": 2008,
        "tmdbId": 155,
        "imdbId": "tt0468569",
        "isExcluded": false,
        "isExisting": true,
        "isTrending": false,
        "isPopular": true,
        "isRecommendation": false,
        "lists": [1, 3]
    })
}

/// A Radarr serving the import-list suggestions.
fn suggesting() -> Radarr {
    let server = Radarr::new();
    server.respond(
        Method::GET,
        "/api/v3/importlist/movie",
        Canned::json(&json!([suggestion()])),
    );
    server
}

/// Asserts `server` received exactly one `GET /api/v3/importlist/movie`.
fn assert_listed(server: &Radarr) {
    assert_eq!(
        sent(server),
        [(Method::GET, "/api/v3/importlist/movie".to_owned(), None)]
    );
}

#[test]
fn list_movies_table_shows_discovery_columns() {
    let server = suggesting();
    let run = server.run(["import-list-movies", "list"]);
    let stdout = run.success();
    assert_listed(&server);
    let header = stdout
        .lines()
        .find(|line| line.contains("TMDB"))
        .expect("header row");
    assert_eq!(
        cells(header),
        [
            "Title",
            "Year",
            "TMDB ID",
            "In Library",
            "Excluded",
            "Import List IDs"
        ]
    );
    let row = stdout
        .lines()
        .find(|line| line.contains("The Dark Knight"))
        .expect("movie row");
    assert_eq!(
        cells(row),
        ["The Dark Knight", "2008", "155", "Yes", "No", "1, 3"]
    );
}

/// Splits one rendered table line into its trimmed cell texts.
fn cells(line: &str) -> Vec<&str> {
    line.split('|')
        .map(str::trim)
        .filter(|cell| !cell.is_empty())
        .collect()
}

#[test]
fn list_movies_csv_has_raw_flags_under_the_wire_keys() {
    let server = suggesting();
    assert_eq!(
        server
            .run(["import-list-movies", "list", "--output", "csv"])
            .success(),
        "title,year,tmdbId,isExisting,isExcluded,lists\nThe Dark Knight,2008,155,true,false,\"1, 3\"\n",
    );
    assert_listed(&server);
}

#[test]
fn list_movies_json_keeps_every_field_but_the_unset_id() {
    let server = suggesting();
    let run = server.run(["import-list-movies", "list", "--output", "json"]);
    let stdout = run.success();
    assert_listed(&server);
    assert!(stdout.contains("\"isExisting\""));
    let parsed: Value = serde_json::from_str(stdout).expect("JSON output");
    let mut expected = suggestion();
    expected
        .as_object_mut()
        .expect("suggestion is an object")
        .remove("id");
    assert_eq!(parsed, json!([expected]));
}

/// A manual-import candidate as `manual-import list -o json` prints it: the
/// movie match is only in `movie`, with no `movieId`.
fn candidate() -> Value {
    fixture("manual_import/heat_candidate")
}

fn quality() -> Value {
    json!({
        "quality": {
            "id": 7,
            "name": "Bluray-1080p",
            "source": "bluray",
            "resolution": 1080,
            "modifier": "none"
        },
        "revision": {"version": 1, "real": 0, "isRepack": false}
    })
}

/// A reprocessed item as `POST /manualimport` returns it, with a rejection.
fn reprocessed() -> Value {
    fixture("manual_import_reprocess/heat_not_an_upgrade")
}

/// The `ManualImport` command Radarr queues for a commit.
fn queued_import() -> Value {
    json!({
        "id": 51,
        "name": "ManualImport",
        "commandName": "Manual Import",
        "priority": "high",
        "status": "queued",
        "queued": "2026-10-19T10:00:00Z",
        "trigger": "manual",
        "sendUpdatesToClient": true,
        "updateScheduledTask": true
    })
}

/// A Radarr answering the reprocess with [`reprocessed`].
fn reprocessing() -> Radarr {
    let server = Radarr::new();
    server.respond(
        Method::POST,
        "/api/v3/manualimport",
        Canned::json(&json!([reprocessed()])),
    );
    server
}

/// Asserts `server` received exactly the reprocess of [`candidate`].
fn assert_reprocessed(server: &Radarr) {
    assert_eq!(
        sent(server),
        [(
            Method::POST,
            "/api/v3/manualimport".to_owned(),
            Some(json!([candidate()]))
        )]
    );
}

#[test]
fn manual_reprocess_json_prints_the_returned_items() {
    let server = reprocessing();
    let run = server.run_with_stdin(
        [
            "manual-import",
            "reprocess",
            "--file",
            "-",
            "--output",
            "json",
        ],
        &json!([candidate()]).to_string(),
    );
    let stdout = run.success();
    assert_reprocessed(&server);
    let parsed: Value = serde_json::from_str(stdout).expect("JSON output");
    assert_eq!(parsed, json!([reprocessed()]));
    assert!(!stdout.contains("Submitted"), "{stdout}");
    assert!(run.err.is_empty(), "reprocess prints nothing to stderr");
}

#[test]
fn manual_reprocess_table_shows_the_match_without_claiming_an_import() {
    let server = reprocessing();
    let run = server.run_with_stdin(
        ["manual-import", "reprocess", "--file", "-"],
        &json!([candidate()]).to_string(),
    );
    let stdout = run.success();
    assert_reprocessed(&server);
    let header = stdout
        .lines()
        .find(|line| line.contains("Path"))
        .expect("header row");
    assert_eq!(
        cells(header),
        ["ID", "Path", "Movie", "Quality", "Release Group"]
    );
    let row = stdout
        .lines()
        .find(|line| line.contains("Heat.1995.1080p.mkv"))
        .expect("item row");
    assert_eq!(
        cells(row),
        [
            "/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv",
            "Heat",
            "Bluray-1080p",
            "GRP"
        ]
    );
    assert!(!stdout.contains("Submitted"), "{stdout}");
    assert!(!stdout.to_lowercase().contains("import"), "{stdout}");
}

#[test]
fn manual_commit_without_import_mode_is_a_usage_error() {
    let server = Radarr::new();
    server
        .server()
        .fallback(Canned::status(201).with_json(&queued_import()));
    let run = server.run_with_stdin(
        ["-y", "manual-import", "commit", "--file", "-"],
        &json!([candidate()]).to_string(),
    );
    let err = run.failure(2);
    assert!(err.contains("--import-mode"), "{err}");
    assert_eq!(sent(&server), []);
}

#[test]
fn manual_commit_maps_candidate_movie_id_and_queues_manual_import() {
    let server = Radarr::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&queued_import()),
    );
    let run = server.run_with_stdin(
        [
            "-y",
            "manual-import",
            "commit",
            "--file",
            "-",
            "--import-mode",
            "move",
            "--output",
            "json",
        ],
        &json!([candidate()]).to_string(),
    );
    let stderr = run.failure(4);
    let expected = json!({
            "name": "ManualImport",
            "files": [{
                "path": "/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv",
                "folderName": "Heat.1995.1080p",
                "movieId": 12,
                "quality": quality(),
                "languages": [{"id": 1, "name": "English"}],
                "releaseGroup": "GRP",
                "indexerFlags": 0,
                "downloadId": "ABC123"
            }],
            "importMode": "move"
    });
    assert_eq!(
        sent(&server),
        [(Method::POST, "/api/v3/command".to_owned(), Some(expected))]
    );
    let parsed: Value = serde_json::from_str(&run.out).expect("JSON output");
    assert_eq!(
        parsed,
        json!({"operation": "import", "commandIds": [51], "count": 1, "queued": true})
    );
    assert_eq!(
        stderr,
        "radarr: import queued as command 51; follow it with `radarr commands get 51`\n"
    );
}

#[test]
fn manual_commit_without_a_movie_id_fails_before_any_request() {
    let server = Radarr::new();
    server
        .server()
        .fallback(Canned::status(201).with_json(&queued_import()));
    let mut unmatched = candidate();
    unmatched["movie"] = Value::Null;
    let run = server.run_with_stdin(
        [
            "-y",
            "manual-import",
            "commit",
            "--file",
            "-",
            "--import-mode",
            "copy",
        ],
        &json!([unmatched]).to_string(),
    );
    assert_ne!(run.code, std::process::ExitCode::SUCCESS, "{run:?}");
    assert!(run.err.contains("has no movie id"), "{run:?}");
    assert_eq!(sent(&server), []);
}
