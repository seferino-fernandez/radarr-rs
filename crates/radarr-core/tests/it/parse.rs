//! Offline integration tests for [`Parse::title`](radarr_core::client::Parse::title)
//! against an in-memory Radarr.

use crate::common;

use radarr_core::Error;
use radarr_core::Method;
use radarr_core::testing::{Canned, InMemory};

const TITLE: &str = "The.Matrix.1999.Remastered.1080p.BluRay.x264-SPARKS";

/// The `parsedMovieInfo` Radarr returns for [`TITLE`].
fn parsed_movie_info() -> serde_json::Value {
    serde_json::json!({
        "movieTitles": ["The Matrix"],
        "originalTitle": TITLE,
        "releaseTitle": TITLE,
        "simpleReleaseTitle": TITLE,
        "quality": {
            "quality": {"id": 7, "name": "Bluray-1080p", "source": "bluray", "resolution": 1080, "modifier": "none"},
            "revision": {"version": 1, "real": 0, "isRepack": false}
        },
        "languages": [{"id": 1, "name": "English"}],
        "releaseGroup": "SPARKS",
        "releaseHash": "",
        "edition": "Remastered",
        "year": 1999,
        "imdbId": "",
        "tmdbId": 0,
        "movieTitle": "The Matrix",
        "primaryMovieTitle": "The Matrix"
    })
}

/// A full `ParseResource`: parsed info, matched movie, languages, custom
/// formats and score.
fn full_parse_resource(title: &str) -> serde_json::Value {
    serde_json::json!({
        "title": title,
        "parsedMovieInfo": parsed_movie_info(),
        "movie": {
            "id": 42,
            "title": "The Matrix",
            "sortTitle": "matrix",
            "status": "released",
            "year": 1999,
            "path": "/movies/The Matrix (1999)",
            "qualityProfileId": 4,
            "monitored": true,
            "tmdbId": 603,
            "imdbId": "tt0133093",
            "titleSlug": "603"
        },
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

#[tokio::test]
async fn parse_sends_title_and_parses_full_resource() {
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/parse",
        Canned::status(200).with_json(&full_parse_resource(TITLE)),
    );

    let parsed = common::client(&server)
        .parse()
        .title(TITLE)
        .await
        .unwrap()
        .into_inner();
    common::assert_query(&server, "GET", "/api/v3/parse", &[("title", TITLE)]);

    assert_eq!(parsed.title, Some(TITLE.to_string()));
    let movie = parsed.movie.unwrap();
    assert_eq!(movie.id, Some(common::id(42)));
    assert_eq!(movie.title, Some("The Matrix".to_string()));
    assert_eq!(movie.year, Some(1999));
    let info = parsed.parsed_movie_info.unwrap();
    assert_eq!(info.movie_titles, Some(vec!["The Matrix".to_string()]));
    assert_eq!(info.year, Some(1999));
    assert_eq!(info.edition, Some("Remastered".to_string()));
    assert_eq!(info.release_group, Some("SPARKS".to_string()));
    let quality = info.quality.unwrap().quality.unwrap();
    assert_eq!(quality.name, Some("Bluray-1080p".to_string()));
    let languages = parsed.languages.unwrap();
    assert_eq!(languages[0].name, Some("English".to_string()));
    let custom_formats = parsed.custom_formats.unwrap();
    assert_eq!(custom_formats[0].name, Some("Remaster".to_string()));
    assert_eq!(parsed.custom_format_score, Some(25));
    common::assert_query_param(&server, &Method::GET, "/api/v3/parse", "title", Some(TITLE));
    common::assert_count(&server, &Method::GET, "/api/v3/parse", 1);
}

#[tokio::test]
async fn parse_encodes_a_title_with_spaces_and_dots() {
    let server = InMemory::new();
    let spaced = "The Matrix 1999 Remastered 1080p.BluRay.x264-SPARKS";
    server.respond(
        Method::GET,
        "/api/v3/parse",
        Canned::status(200).with_json(&full_parse_resource(spaced)),
    );

    let parsed = common::client(&server)
        .parse()
        .title(spaced)
        .await
        .unwrap()
        .into_inner();
    common::assert_query(&server, "GET", "/api/v3/parse", &[("title", spaced)]);

    assert_eq!(parsed.title, Some(spaced.to_string()));
    assert_eq!(parsed.movie.unwrap().id, Some(common::id(42)));
    common::assert_query_param(
        &server,
        &Method::GET,
        "/api/v3/parse",
        "title",
        Some(spaced),
    );
    common::assert_count(&server, &Method::GET, "/api/v3/parse", 1);
}

#[tokio::test]
async fn parse_accepts_title_only_partial_result() {
    // Radarr returns only the title when nothing in it parses.
    let server = InMemory::new();
    let unparsable = "Holiday Photos 2019";
    server.respond(
        Method::GET,
        "/api/v3/parse",
        Canned::status(200).with_json(&serde_json::json!({"title": unparsable})),
    );

    let parsed = common::client(&server)
        .parse()
        .title(unparsable)
        .await
        .unwrap();
    common::assert_query(&server, "GET", "/api/v3/parse", &[("title", unparsable)]);

    assert_eq!(parsed.title, Some(unparsable.to_string()));
    assert!(parsed.parsed_movie_info.is_none());
    assert!(parsed.movie.is_none());
    assert!(parsed.custom_formats.is_none());
    assert!(parsed.custom_format_score.is_none());
    common::assert_query_param(
        &server,
        &Method::GET,
        "/api/v3/parse",
        "title",
        Some(unparsable),
    );
    common::assert_count(&server, &Method::GET, "/api/v3/parse", 1);
}

#[tokio::test]
async fn parse_accepts_parsed_info_without_movie() {
    // Radarr returns the title and parsed info when no library movie matches.
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/parse",
        Canned::status(200).with_json(&serde_json::json!({
            "title": TITLE,
            "parsedMovieInfo": parsed_movie_info()
        })),
    );

    let parsed = common::client(&server)
        .parse()
        .title(TITLE)
        .await
        .unwrap()
        .into_inner();
    common::assert_query(&server, "GET", "/api/v3/parse", &[("title", TITLE)]);

    assert!(parsed.movie.is_none());
    assert!(parsed.custom_formats.is_none());
    let info = parsed.parsed_movie_info.unwrap();
    assert_eq!(info.movie_title, Some("The Matrix".to_string()));
    assert_eq!(info.year, Some(1999));
    common::assert_query_param(&server, &Method::GET, "/api/v3/parse", "title", Some(TITLE));
    common::assert_count(&server, &Method::GET, "/api/v3/parse", 1);
}

#[tokio::test]
async fn parse_blank_title_errors_before_request() {
    let server = InMemory::new();
    // If the blank-title check let the call through, this would answer it.
    server.fallback(Canned::ok());

    let client = common::client(&server);
    for blank in ["", "   ", "\t\n"] {
        let err = client.parse().title(blank).await.unwrap_err();
        let Error::InvalidInput { message, .. } = err else {
            panic!("expected Error::InvalidInput for {blank:?}, got {err:?}");
        };
        assert_eq!(message, "release title is blank; cannot parse it");
    }
    assert_eq!(server.requests(), []);
}
