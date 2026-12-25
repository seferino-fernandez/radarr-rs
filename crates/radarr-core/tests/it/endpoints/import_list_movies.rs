use super::{Matching, requests_matching};
use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

#[tokio::test]
async fn import_list_movies_parses_hand_rolled_body() {
    let server = radarr_core::testing::InMemory::new();
    let body = common::fixture("import_list_movie_list/dark_knight");
    server.respond(Method::GET, "/api/v3/importlist/movie", Canned::json(&body));

    let query = radarr_core::client::ImportListMoviesQuery {
        recommendations: true,
        trending: false,
        popular: true,
    };
    let movies = common::client(&server)
        .import_list_movies()
        .list(query)
        .await
        .unwrap();
    assert_eq!(
        movies,
        serde_json::from_value::<Vec<models::ImportListMoviesResource>>(body.clone()).unwrap()
    );
    let written = serde_json::to_value(&movies).unwrap();
    for popularity in ["/0/popularity", "/0/collection/movies/0/popularity"] {
        assert_eq!(written.pointer(popularity), body.pointer(popularity));
    }
    assert_eq!(movies.len(), 1);
    let movie = &movies[0];
    assert_eq!(movie.title, Some("The Dark Knight".to_string()));
    assert_eq!(movie.tmdb_id, Some(common::id(155)));
    assert_eq!(movie.year, Some(2008));
    assert_eq!(movie.is_existing, Some(true));
    assert_eq!(movie.is_excluded, Some(false));
    assert_eq!(movie.is_trending, Some(false));
    assert_eq!(movie.is_popular, Some(true));
    assert_eq!(movie.is_recommendation, Some(true));
    assert_eq!(movie.lists, Some(vec![common::id(1), common::id(3)]));

    let collection = movie.collection.as_ref().unwrap();
    assert_eq!(collection.tmdb_id, Some(common::id(263)));
    let collection_movies = collection.movies.clone().unwrap();
    assert_eq!(collection_movies.len(), 1);
    let begins = &collection_movies[0];
    assert_eq!(begins.title, Some("Batman Begins".to_string()));
    assert_eq!(begins.tmdb_id, Some(common::id(272)));
    assert_eq!(begins.collection_tmdb_id, Some(common::id(263)));
    let alternative_titles = begins.alternative_titles.clone().unwrap();
    assert_eq!(alternative_titles[0].title, Some("Batman 5".to_string()));
    assert_eq!(
        alternative_titles[0].source_type,
        Some(models::SourceType::Tmdb)
    );
    let translations = begins.translations.clone().unwrap();
    assert_eq!(
        translations[0]
            .language
            .as_ref()
            .and_then(|language| language.name.clone()),
        Some("English".to_string())
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/importlist/movie",
        &[
            ("includeRecommendations", "true"),
            ("includeTrending", "false"),
            ("includePopular", "true"),
        ],
    );
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/importlist/movie",
            &Matching {
                query: &[
                    ("includeRecommendations", "true"),
                    ("includeTrending", "false"),
                    ("includePopular", "true")
                ],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[test]
fn import_list_movies_preview_deserializes_as_add_payload() {
    // An import-list movie add takes `MovieResource[]`, and a caller can pass
    // it the preview's JSON output, so the preview shape must parse as one.
    let preview = models::ImportListMoviesResource {
        title: Some("The Dark Knight".to_string()),
        tmdb_id: Some(common::id(155)),
        is_existing: Some(false),
        lists: Some(vec![common::id(1), common::id(3)]),
        collection: Some(models::MovieCollection {
            title: Some("The Dark Knight Collection".to_string()),
            tmdb_id: Some(common::id(263)),
            movies: Some(vec![models::MovieMetadata {
                tmdb_id: Some(common::id(272)),
                ..models::MovieMetadata::default()
            }]),
            ..models::MovieCollection::default()
        }),
        ..models::ImportListMoviesResource::default()
    };
    let json = serde_json::to_string(&preview).unwrap();
    let movie: models::MovieResource = serde_json::from_str(&json).unwrap();
    assert_eq!(movie.title, Some("The Dark Knight".to_string()));
    assert_eq!(movie.tmdb_id, Some(common::id(155)));
}

#[tokio::test]
async fn import_list_movies_add_sends_array() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([{"id":9,"title":"Heat","tmdbId":949},{"id":4,"title":"Alien","tmdbId":348}]);
    server.respond(
        Method::POST,
        "/api/v3/importlist/movie",
        Canned::status(200).with_json(&fixture),
    );

    let movie = models::MovieResource {
        title: Some("Heat".to_string()),
        tmdb_id: Some(common::id(949)),
        ..models::MovieResource::default()
    };
    let result = common::client(&server)
        .import_list_movies()
        .create(vec![
            movie,
            serde_json::from_value(serde_json::json!({"title":"Alien","tmdbId":348})).unwrap(),
        ])
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "POST", "/api/v3/importlist/movie", &[]);
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/importlist/movie",
            &Matching {
                body: Some(
                    &serde_json::json!([{ "title": "Heat", "tmdbId": 949 }, {"title": "Alien", "tmdbId": 348}]),
                ),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}

#[tokio::test]
async fn import_list_movies_sends_opposite_flags() {
    let server = radarr_core::testing::InMemory::new();
    let fixture =
        serde_json::json!([{"title":"Heat","tmdbId":949},{"title":"The Dark Knight","tmdbId":155}]);
    server.respond(
        Method::GET,
        "/api/v3/importlist/movie",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .import_list_movies()
        .list(radarr_core::client::ImportListMoviesQuery {
            recommendations: false,
            trending: true,
            popular: false,
        })
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::ImportListMoviesResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/importlist/movie",
        &[
            ("includeRecommendations", "false"),
            ("includeTrending", "true"),
            ("includePopular", "false"),
        ],
    );
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/importlist/movie",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}
