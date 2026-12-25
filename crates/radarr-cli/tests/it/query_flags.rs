//! End-to-end query flag forwarding and visible defaults.

use radarr_core::Method;
use radarr_core::testing::Canned;

use crate::common::Radarr;

#[expect(
    clippy::expect_used,
    reason = "callers pass literal HTTP method names, and exactly one request is asserted first"
)]
fn check(
    verb: &str,
    endpoint: &str,
    body: &serde_json::Value,
    args: &[&str],
    expected: &[(&str, &str)],
) {
    let method = Method::from_bytes(verb.as_bytes()).expect("an HTTP method");
    let server = Radarr::new();
    server.respond(method.clone(), endpoint, Canned::json(body));
    server.run(args).success();
    let requests = server.requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    let request = requests.first().expect("one request");
    assert_eq!(request.method(), &method);
    assert_eq!(request.path(), endpoint);
    let mut actual = request.query().to_vec();
    let mut expected: Vec<(String, String)> = expected
        .iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect();
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected, "full CLI query-pair multiset");
}

#[test]
fn queue_all_filters() {
    check(
        "GET",
        "/api/v3/queue",
        &serde_json::json!({}),
        &[
            "queue",
            "list",
            "--movie-ids",
            "1,2",
            "--status",
            "downloading",
            "--status",
            "paused",
            "--protocol",
            "torrent",
            "--include-unknown-movie-items",
        ],
        &[
            ("page", "1"),
            ("pageSize", "50"),
            ("movieIds", "1"),
            ("movieIds", "2"),
            ("status", "downloading"),
            ("status", "paused"),
            ("protocol", "torrent"),
            ("includeUnknownMovieItems", "true"),
        ],
    );
}

#[test]
fn history_movie_file_deleted_uses_code_six() {
    check(
        "GET",
        "/api/v3/history",
        &serde_json::json!({}),
        &[
            "history",
            "list",
            "--event-type",
            "movieFileDeleted",
            "--download-id",
            "abc",
        ],
        &[
            ("page", "1"),
            ("pageSize", "50"),
            ("sortKey", "date"),
            ("sortDirection", "descending"),
            ("eventType", "6"),
            ("downloadId", "abc"),
        ],
    );
}

#[test]
fn blocklist_defaults_to_the_newest_first() {
    check(
        "GET",
        "/api/v3/blocklist",
        &serde_json::json!({}),
        &["blocklist", "list", "--page", "2", "--page-size", "10"],
        &[
            ("page", "2"),
            ("pageSize", "10"),
            ("sortKey", "date"),
            ("sortDirection", "descending"),
        ],
    );
}

#[test]
fn calendar_tags() {
    check(
        "GET",
        "/api/v3/calendar",
        &serde_json::json!([]),
        &["calendar", "list", "--start", "2026-01-01", "--tags", "a,b"],
        &[("start", "2026-01-01T00:00:00+00:00"), ("tags", "a,b")],
    );
}

#[test]
fn movie_file_movie_ids_only() {
    check(
        "GET",
        "/api/v3/moviefile",
        &serde_json::json!([]),
        &["movie-files", "list", "--movie-ids", "1,2"],
        &[("movieId", "1"), ("movieId", "2")],
    );
}

#[test]
fn queue_change_category() {
    check(
        "DELETE",
        "/api/v3/queue/bulk",
        &serde_json::json!({}),
        &[
            "-y",
            "queue",
            "delete",
            "--ids",
            "1,2",
            "--change-category",
            "true",
            "--remove-from-client",
            "false",
        ],
        &[
            ("removeFromClient", "false"),
            ("blocklist", "false"),
            ("skipRedownload", "false"),
            ("changeCategory", "true"),
        ],
    );
}

#[test]
fn naming_candidate() {
    check(
        "GET",
        "/api/v3/config/naming/examples",
        &serde_json::json!({}),
        &[
            "settings",
            "naming",
            "examples",
            "--id",
            "1",
            "--standard-movie-format",
            "X",
            "--rename-movies",
            "false",
            "--replace-illegal-characters",
            "true",
            "--colon-replacement-format",
            "spaceDash",
            "--movie-folder-format",
            "Y",
            "--resource-name",
            "candidate",
        ],
        &[
            ("id", "1"),
            ("standardMovieFormat", "X"),
            ("renameMovies", "false"),
            ("replaceIllegalCharacters", "true"),
            ("colonReplacementFormat", "spaceDash"),
            ("movieFolderFormat", "Y"),
            ("resourceName", "candidate"),
        ],
    );
}

#[test]
fn movie_list_filters() {
    check(
        "GET",
        "/api/v3/movie",
        &serde_json::json!([]),
        &["movies", "list", "--tmdb-id", "12", "--language-id", "3"],
        &[("tmdbId", "12"), ("languageId", "3")],
    );
}

#[test]
fn movie_delete_exclusion() {
    check(
        "DELETE",
        "/api/v3/movie/1",
        &serde_json::json!({}),
        &["-y", "movies", "delete", "1", "--add-import-exclusion"],
        &[("deleteFiles", "false"), ("addImportExclusion", "true")],
    );
}

#[test]
fn history_of_one_movie_reads_its_unpaged_history() {
    check(
        "GET",
        "/api/v3/history/movie",
        &serde_json::json!([]),
        &[
            "history",
            "list",
            "--movie-id",
            "1",
            "--event-type",
            "movieFileDeleted",
        ],
        &[("movieId", "1"), ("eventType", "movieFileDeleted")],
    );
}

#[test]
fn alternative_titles_metadata_only() {
    check(
        "GET",
        "/api/v3/alttitle",
        &serde_json::json!([]),
        &["movies", "alternative-titles", "--movie-metadata-id", "2"],
        &[("movieMetadataId", "2")],
    );
}

#[test]
fn credits_both_ids() {
    check(
        "GET",
        "/api/v3/credit",
        &serde_json::json!([]),
        &[
            "movies",
            "credits",
            "--movie-id",
            "1",
            "--movie-metadata-id",
            "2",
        ],
        &[("movieId", "1"), ("movieMetadataId", "2")],
    );
}

#[test]
fn movie_file_ids_only() {
    check(
        "GET",
        "/api/v3/moviefile",
        &serde_json::json!([]),
        &["movie-files", "list", "--movie-file-ids", "9"],
        &[("movieFileIds", "9")],
    );
}

#[test]
fn queue_help_shows_the_paging_defaults() {
    let server = Radarr::new();
    let run = server.run(["queue", "list", "--help"]);
    let help = run.success();
    let option = help.split("--page-size").nth(1).expect("page-size option");
    assert!(
        option
            .split("\n  -")
            .next()
            .expect("option help")
            .contains("[default: 50]"),
        "{help}"
    );
}

#[test]
fn titles_and_credits_without_an_id_are_those_of_every_movie() {
    for (command, route) in [
        ("alternative-titles", "/api/v3/alttitle"),
        ("credits", "/api/v3/credit"),
    ] {
        check(
            "GET",
            route,
            &serde_json::json!([]),
            &["movies", command],
            &[],
        );
    }
}

#[test]
fn a_movie_file_list_takes_movies_or_files_and_not_both() {
    let server = Radarr::new();
    for (flags, reason) in [
        (&[][..], "name at least one movie or movie file"),
        (
            &["--movie-ids", "1", "--movie-file-ids", "9"],
            "Radarr ignores them next to movie ids",
        ),
    ] {
        let run = server.run([&["movie-files", "list"][..], flags].concat());
        assert!(run.failure(2).contains(reason), "{run:?}");
    }
    assert_eq!(server.requests(), []);
}
