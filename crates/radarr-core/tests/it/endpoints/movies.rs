use super::{Matching, requests_matching};
use crate::common;

use radarr_core::client::{AddImportExclusion, DeleteFiles, MoveFiles, MovieListQuery};
use radarr_core::testing::Canned;
use radarr_core::{Error, Method, models};

#[tokio::test]
async fn movie_list_parses_collection() {
    let (server, client) = common::server();
    let fixture = common::fixture("movie_list/heat_and_sicario");
    server.respond(Method::GET, "/api/v3/movie", Canned::json(&fixture));

    let movies = client
        .movies()
        .list(MovieListQuery::default())
        .await
        .unwrap();
    assert_eq!(movies.len(), 2);
    assert_eq!(movies[0].title, Some("Heat".to_string()));
    assert_eq!(movies[1].tmdb_id, Some(common::id(273_481)));
    assert_eq!(
        movies,
        serde_json::from_value::<Vec<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/movie", &[]);
}

#[tokio::test]
async fn movie_add_sends_body_and_decodes_response() {
    let (server, client) = common::server();
    let input = serde_json::json!({"title": "Heat", "tmdbId": 949});
    let response = serde_json::json!({"id": 7, "title": "Heat", "tmdbId": 949});
    let expected_body_1 = input.clone();
    server.respond(
        Method::POST,
        "/api/v3/movie",
        Canned::status(201).with_json(&response),
    );

    let result = client
        .movies()
        .create(serde_json::from_value(input).unwrap())
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<models::MovieResource>(response).unwrap()
    );
    common::assert_query(&server, "POST", "/api/v3/movie", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::POST, "/api/v3/movie")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "POST /api/v3/movie"
    );
}

#[tokio::test]
async fn movie_update_sends_body_and_decodes_response() {
    let (server, client) = common::server();
    let input = serde_json::json!({"id": 7, "title": "Heat", "monitored": false});
    let response = serde_json::json!({"id": 7, "title": "Heat", "monitored": true});
    let expected_body_1 = input.clone();
    server.respond(
        Method::PUT,
        "/api/v3/movie/7",
        Canned::status(202).with_json(&response),
    );

    let result = client
        .movies()
        .update(
            common::id(7),
            serde_json::from_value(input).unwrap(),
            MoveFiles::No,
        )
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<models::MovieResource>(response).unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/movie/7", &[("moveFiles", "false")]);
    assert_eq!(
        common::sent_to(&server, &Method::PUT, "/api/v3/movie/7")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "PUT /api/v3/movie/7"
    );
}

#[tokio::test]
async fn a_movie_read_and_written_back_keeps_every_value() {
    let (server, client) = common::server();
    let fixture = common::fixture("movie/populated");
    server.respond(Method::GET, "/api/v3/movie/7", Canned::json(&fixture));
    server.respond(
        Method::PUT,
        "/api/v3/movie/7",
        Canned::status(202).with_json(&fixture),
    );

    let movie = client.movies().get(common::id(7)).await.unwrap();
    client
        .movies()
        .update(common::id(7), movie, MoveFiles::No)
        .await
        .unwrap();
    let sent = common::sent_to(&server, &Method::PUT, "/api/v3/movie/7");
    assert_eq!(sent[0].body(), Some(&fixture));
}

#[tokio::test]
async fn movie_delete_sends_true() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/movie/7", Canned::status(204));

    client
        .movies()
        .delete(common::id(7), DeleteFiles::Delete, AddImportExclusion::No)
        .await
        .unwrap();
    common::assert_query(
        &server,
        "DELETE",
        "/api/v3/movie/7",
        &[("deleteFiles", "true"), ("addImportExclusion", "false")],
    );
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/movie/7").len(),
        1,
        "DELETE /api/v3/movie/7"
    );
}

#[tokio::test]
async fn movie_delete_sends_false() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/movie/7", Canned::status(204));

    client
        .movies()
        .delete(common::id(7), DeleteFiles::Keep, AddImportExclusion::No)
        .await
        .unwrap();
    common::assert_query(
        &server,
        "DELETE",
        "/api/v3/movie/7",
        &[("deleteFiles", "false"), ("addImportExclusion", "false")],
    );
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/movie/7").len(),
        1,
        "DELETE /api/v3/movie/7"
    );
}

#[tokio::test]
async fn movie_get_types_statistics_movie_file_qualities() {
    let (server, client) = common::server();
    let fixture = common::fixture("movie/heat_with_statistics");
    server.respond(Method::GET, "/api/v3/movie/1", Canned::json(&fixture));

    let movie = client.movies().get(common::id(1)).await.unwrap();
    assert_eq!(
        movie,
        serde_json::from_value::<models::MovieResource>(fixture).unwrap()
    );
    let statistics = movie.statistics.unwrap();
    let qualities = statistics.movie_file_qualities.as_deref().unwrap();
    assert_eq!(qualities.len(), 1);
    assert_eq!(qualities[0].name, Some("Bluray-1080p".to_string()));
    assert_eq!(qualities[0].source, Some(models::QualitySource::Bluray));
    assert_eq!(qualities[0].resolution, Some(1080));
    assert!(statistics.extra.get("movieFileQualities").is_none());
    common::assert_query(&server, "GET", "/api/v3/movie/1", &[]);
}

#[tokio::test]
async fn movie_lookup_sends_term_and_parses() {
    let (server, client) = common::server();
    let fixture = common::fixture("movie_list/heat_lookup");
    server.respond(Method::GET, "/api/v3/movie/lookup", Canned::json(&fixture));

    let results = client.movies().lookup("heat").await.unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].tmdb_id, Some(common::id(949)));
    assert_eq!(
        results,
        serde_json::from_value::<Vec<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/movie/lookup", &[("term", "heat")]);
    assert_ne!(
        common::sent_to(&server, &Method::GET, "/api/v3/movie/lookup")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "term" && value == "heat"))
            .count(),
        0,
        "GET /api/v3/movie/lookup"
    );
}

#[tokio::test]
async fn movie_lookup_tmdb_sends_the_tmdb_id_and_parses_one_movie() {
    let (server, client) = common::server();
    let fixture = serde_json::json!({"title": "The Matrix", "tmdbId": 603, "year": 1999});
    server.respond(
        Method::GET,
        "/api/v3/movie/lookup/tmdb",
        Canned::json(&fixture),
    );

    let movie = client.movies().lookup_tmdb(common::id(603)).await.unwrap();
    assert_eq!(
        movie,
        serde_json::from_value::<models::MovieResource>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/movie/lookup/tmdb",
        &[("tmdbId", "603")],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/movie/lookup/tmdb")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "tmdbId" && value == "603"))
            .count(),
        1,
        "GET /api/v3/movie/lookup/tmdb"
    );
}

#[tokio::test]
async fn rate_limited_maps_to_rate_limited_error() {
    let (server, client) = common::server();
    server.respond(Method::GET, "/api/v3/movie/9", Canned::status(429));

    let err = client.movies().get(common::id(9)).await.unwrap_err();
    assert!(matches!(err, Error::RateLimited { .. }));
}

#[tokio::test]
async fn movie_get_404_maps_to_not_found() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/movie/9",
        Canned::status(404).with_json(&serde_json::json!({"message": "not found"})),
    );

    let err = client.movies().get(common::id(9)).await.unwrap_err();
    assert_eq!(err.to_string(), "Movie 9 not found.");
}

#[tokio::test]
async fn movie_bulk_edit_sends_editor_body() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([{"id":3,"title":"Zulu","monitored":true},{"id":1,"title":"Heat","monitored":true},{"id":2,"title":"Alpha","monitored":true}]);
    server.respond(
        Method::PUT,
        "/api/v3/movie/editor",
        Canned::status(200).with_json(&fixture),
    );

    let editor = models::MovieEditorResource {
        movie_ids: Some(vec![common::id(1), common::id(2), common::id(3)]),
        monitored: Some(true),
        quality_profile_id: Some(common::id(4)),
        move_files: Some(false),
        delete_files: Some(false),
        add_import_exclusion: Some(false),
        ..Default::default()
    };
    let result = common::client(&server)
        .movies()
        .bulk_edit(editor)
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/movie/editor", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/movie/editor",
            &Matching {
                body: Some(&serde_json::json!({
                    "movieIds": [1, 2, 3],
                    "monitored": true,
                    "qualityProfileId": 4,
                    "moveFiles": false,
                    "deleteFiles": false,
                    "addImportExclusion": false
                })),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn movie_bulk_delete_sends_ids_and_flags() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::DELETE, "/api/v3/movie/editor", Canned::status(200));

    common::client(&server)
        .movies()
        .bulk_delete(
            vec![common::id(5), common::id(6)],
            DeleteFiles::Delete,
            AddImportExclusion::No,
        )
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/movie/editor", &[]);
    assert!(
        requests_matching(
            &server,
            "DELETE",
            "/api/v3/movie/editor",
            &Matching {
                body: Some(&serde_json::json!({
                    "movieIds": [5, 6],
                    "deleteFiles": true,
                    "addImportExclusion": false
                })),
                ..Matching::default()
            }
        ) > 0,
        "no matching DELETE request"
    );
}

#[tokio::test]
async fn movie_bulk_delete_sends_keep_and_exclusion() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::DELETE, "/api/v3/movie/editor", Canned::status(200));

    common::client(&server)
        .movies()
        .bulk_delete(
            vec![common::id(5), common::id(6)],
            DeleteFiles::Keep,
            AddImportExclusion::Yes,
        )
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/movie/editor", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "DELETE",
            "/api/v3/movie/editor",
            &Matching {
                body: Some(&serde_json::json!({
                    "movieIds": [5, 6],
                    "deleteFiles": false,
                    "addImportExclusion": true
                })),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn movie_rename_preview_parses_rows() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"movieId": 7, "movieFileId": 11, "existingPath": "a.mkv", "newPath": "b.mkv"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/rename",
        Canned::status(200).with_json(&fixture),
    );

    let rows = common::client(&server)
        .movies()
        .rename_preview(&[common::id(7), common::id(12)])
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].new_path, Some("b.mkv".to_string()));
    assert_eq!(
        rows,
        serde_json::from_value::<Vec<models::RenameMovieResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/rename",
        &[("movieId", "7"), ("movieId", "12")],
    );
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/rename",
            &Matching {
                query: &[("movieId", "7")],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn movie_alternative_titles_parses_rows() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 1, "title": "El Club de la Lucha", "cleanTitle": "elclubdelalucha"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/alttitle",
        Canned::status(200).with_json(&fixture),
    );

    let rows = common::client(&server)
        .movies()
        .alternative_titles(common::id::<models::MovieId>(8))
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, Some("El Club de la Lucha".to_string()));
    assert_eq!(
        rows,
        serde_json::from_value::<Vec<models::AlternativeTitleResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/alttitle", &[("movieId", "8")]);
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/alttitle",
            &Matching {
                query: &[("movieId", "8")],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn movie_extra_files_parses_rows() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 2, "movieId": 9, "relativePath": "movie.en.srt", "extension": ".srt"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/extrafile",
        Canned::status(200).with_json(&fixture),
    );

    let rows = common::client(&server)
        .movies()
        .extra_files(common::id(9))
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].relative_path, Some("movie.en.srt".to_string()));
    assert_eq!(
        rows,
        serde_json::from_value::<Vec<models::ExtraFileResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/extrafile", &[("movieId", "9")]);
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/extrafile",
            &Matching {
                query: &[("movieId", "9")],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn movie_credits_parses_hand_rolled_body() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 1, "personName": "Edward Norton", "character": "The Narrator", "type": "cast"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/credit",
        Canned::status(200).with_json(&fixture),
    );

    let credits = common::client(&server)
        .movies()
        .credits(common::id::<models::MovieId>(10))
        .await
        .unwrap();
    assert_eq!(credits.len(), 1);
    assert_eq!(credits[0].person_name, Some("Edward Norton".to_string()));
    assert_eq!(
        credits,
        serde_json::from_value::<Vec<models::CreditResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/credit", &[("movieId", "10")]);
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/credit",
            &Matching {
                query: &[("movieId", "10")],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn movie_import_sends_array_and_parses() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([{"id": 7, "title": "Heat", "tmdbId": 949}]);
    server.respond(
        Method::POST,
        "/api/v3/movie/import",
        Canned::status(200).with_json(&fixture),
    );

    let movie = models::MovieResource {
        title: Some("Heat".to_string()),
        tmdb_id: Some(common::id(949)),
        ..models::MovieResource::default()
    };
    let imported = common::client(&server)
        .movies()
        .import(vec![movie])
        .await
        .unwrap();
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0].id, Some(common::id(7)));
    assert_eq!(
        imported,
        serde_json::from_value::<Vec<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "POST", "/api/v3/movie/import", &[]);
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/movie/import",
            &Matching {
                body: Some(&serde_json::json!([{ "title": "Heat", "tmdbId": 949 }]),),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}
