//! End-to-end tests for `radarr parse title`: JSON output, rejected tabular
//! formats, and the blank-title error.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use crate::common::Radarr;

const TITLE: &str = "The.Matrix.1999.Remastered.1080p.BluRay.x264-SPARKS";

/// A matched `ParseResource` as Radarr returns it for [`TITLE`].
fn matched() -> Value {
    json!({
        "title": TITLE,
        "parsedMovieInfo": {
            "movieTitles": ["The Matrix"],
            "releaseTitle": TITLE,
            "quality": {
                "quality": {"id": 7, "name": "Bluray-1080p", "source": "bluray", "resolution": 1080},
                "revision": {"version": 1, "real": 0, "isRepack": false}
            },
            "languages": [{"id": 1, "name": "English"}],
            "releaseGroup": "SPARKS",
            "edition": "Remastered",
            "year": 1999,
            "movieTitle": "The Matrix"
        },
        "movie": {"id": 42, "title": "The Matrix", "tmdbId": 603, "year": 1999},
        "languages": [{"id": 1, "name": "English"}],
        "customFormats": [{
            "id": 2,
            "name": "Remaster",
            "includeCustomFormatWhenRenaming": false,
            "specifications": []
        }],
        "customFormatScore": 25
    })
}

/// A request as its method, path and query pairs.
type Sent = (Method, String, Vec<(String, String)>);

/// Runs `args` against a Radarr serving [`matched`] for `GET /api/v3/parse`,
/// returns stdout, and asserts the run succeeded after one
/// `GET /api/v3/parse?title=TITLE`.
fn stdout(args: &[&str]) -> String {
    let server = Radarr::new();
    server.respond(Method::GET, "/api/v3/parse", Canned::json(&matched()));
    let out = server.run(args).success().to_owned();
    let sent: Vec<Sent> = server
        .requests()
        .iter()
        .map(|request| {
            (
                request.method().clone(),
                request.path(),
                request.query().to_vec(),
            )
        })
        .collect();
    assert_eq!(
        sent,
        [(
            Method::GET,
            "/api/v3/parse".to_owned(),
            vec![("title".to_owned(), TITLE.to_owned())]
        )]
    );
    out
}

#[test]
fn parse_prints_the_full_resource_as_json_by_default() {
    for args in [
        &["parse", "title", TITLE][..],
        &["--output", "json", "parse", "title", TITLE],
    ] {
        let printed: Value =
            serde_json::from_str(&stdout(args)).unwrap_or_else(|e| panic!("output is JSON: {e}"));
        assert_eq!(printed, matched(), "{args:?}");
    }
}

#[test]
fn parse_rejects_a_tabular_output_before_any_request() {
    let server = Radarr::new();
    server.server().fallback(Canned::json(&matched()));

    for format in ["csv", "table"] {
        let run = server.run(["--output", format, "parse", "title", TITLE]);
        assert_eq!(
            run.failure(2),
            format!("radarr: `parse title` cannot write --output {format}; it supports json\n")
        );
        assert_eq!(run.out, "");
    }
    assert_eq!(server.requests(), [], "no request sent");
}

#[test]
fn parse_blank_title_fails_and_sends_nothing() {
    let server = Radarr::new();
    server.server().fallback(Canned::ok());

    let err = server.run(["parse", "title", "  "]).failure(2).to_owned();
    assert!(err.contains("release title is blank"), "{err}");

    let requests = server.requests();
    assert_eq!(requests, [], "no request sent");
}
