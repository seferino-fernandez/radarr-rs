//! Offline tests of [`RadarrClient`]'s endpoints: the request each method
//! sends and how it decodes canned responses from an in-memory Radarr.

use crate::common;

use radarr_core::client::config;
use radarr_core::client::{
    AddImportExclusion, BlocklistQuery, DeleteFiles, MoveFiles, MovieListQuery,
    NamingExamplesQuery, QueueRemoval,
};
use radarr_core::providers::{DownloadClient, ImportList, Indexer, Metadata, Notification};
use radarr_core::testing::Canned;
use radarr_core::{Config, Error, Method, RadarrClient, models};

#[tokio::test]
async fn system_status_sends_api_key_and_parses() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/system/status",
        Canned::json(&serde_json::json!({"appName": "Radarr", "version": "5.0.0"})),
    );

    let status = client.system().status().await.unwrap();
    assert_eq!(status.app_name, Some("Radarr".to_string()));
    assert_eq!(status.version, Some("5.0.0".to_string()));
    common::assert_query(&server, "GET", "/api/v3/system/status", &[]);
}

#[tokio::test]
async fn system_status_types_is_containerized() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/system/status",
        Canned::json(&serde_json::json!({
            "appName": "Radarr",
            "isDocker": true,
            "isContainerized": true
        })),
    );

    let status = client.system().status().await.unwrap();
    assert_eq!(status.is_containerized, Some(true));
    assert!(status.extra.get("isContainerized").is_none());
    common::assert_query(&server, "GET", "/api/v3/system/status", &[]);
}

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
async fn movie_file_get_decodes_response() {
    let (server, client) = common::server();
    let response =
        serde_json::json!({"id": 10, "movieId": 5, "relativePath": "Heat.mkv", "size": 1_048_576});
    server.respond(Method::GET, "/api/v3/moviefile/10", Canned::json(&response));

    let result = client.movie_files().get(common::id(10)).await.unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<models::MovieFileResource>(response).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/moviefile/10", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/moviefile/10").len(),
        1,
        "GET /api/v3/moviefile/10"
    );
}

#[tokio::test]
async fn movie_file_delete_sends_delete() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/moviefile/10", Canned::status(204));

    client.movie_files().delete(common::id(10)).await.unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/moviefile/10", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/moviefile/10").len(),
        1,
        "DELETE /api/v3/moviefile/10"
    );
}

#[tokio::test]
async fn collection_get_decodes_response() {
    let (server, client) = common::server();
    let response = serde_json::json!({"id": 5, "title": "Heat Collection", "monitored": true});
    server.respond(Method::GET, "/api/v3/collection/5", Canned::json(&response));

    let result = client.collections().get(common::id(5)).await.unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<models::CollectionResource>(response).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/collection/5", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/collection/5").len(),
        1,
        "GET /api/v3/collection/5"
    );
}

#[tokio::test]
async fn collections_without_tmdb_id_sends_no_query() {
    let (server, client) = common::server();
    let response = common::fixture("collection_list/heat_and_alien");
    server.respond(Method::GET, "/api/v3/collection", Canned::json(&response));

    let result = client.collections().list(None).await.unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::CollectionResource>>(response).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/collection", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/collection").len(),
        1,
        "GET /api/v3/collection"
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
async fn movie_file_list_queries_movie_id() {
    let (server, client) = common::server();
    let fixture = serde_json::json!([
        {"id": 10, "movieId": 5, "relativePath": "Heat.mkv", "size": 1_048_576}
    ]);
    server.respond(Method::GET, "/api/v3/moviefile", Canned::json(&fixture));

    let files = client
        .movie_files()
        .list(radarr_core::client::MovieFileQuery {
            movie_ids: vec![common::id(5)],
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].movie_id, Some(common::id(5)));
    assert_eq!(files[0].size, Some(1_048_576));
    assert_eq!(
        files,
        serde_json::from_value::<Vec<models::MovieFileResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/moviefile", &[("movieId", "5")]);
    assert_ne!(
        common::sent_to(&server, &Method::GET, "/api/v3/moviefile")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "movieId" && value == "5"))
            .count(),
        0,
        "GET /api/v3/moviefile"
    );
}

#[tokio::test]
async fn quality_profiles_parses_collection() {
    let (server, client) = common::server();
    let fixture = serde_json::json!([
        {"id": 1, "name": "Any", "upgradeAllowed": false, "cutoff": 1}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/qualityprofile",
        Canned::json(&fixture),
    );

    let profiles = client.quality_profiles().list().await.unwrap();
    assert_eq!(
        profiles,
        serde_json::from_value::<Vec<models::QualityProfileResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/qualityprofile", &[]);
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
async fn missing_api_key_is_rejected() {
    let err = RadarrClient::from_config(&Config::default()).unwrap_err();
    assert!(matches!(err, Error::MissingApiKey));
}

#[tokio::test]
async fn queue_sends_paging_and_parses_records() {
    let (server, client) = common::server();
    let fixture = common::fixture("queue_page/second_page");
    server.respond(Method::GET, "/api/v3/queue", Canned::json(&fixture));

    let result = client
        .queue()
        .list(
            radarr_core::client::Paging {
                page: Some(2),
                page_size: Some(10),
                sort_key: Some("date".into()),
                sort_direction: Some(models::SortDirection::Descending),
            },
            radarr_core::client::QueueQuery {
                movie_ids: vec![common::id(5)],
                include_movie: Some(true),
                ..Default::default()
            },
        )
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<models::Page<models::QueueResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/queue",
        &[
            ("page", "2"),
            ("pageSize", "10"),
            ("sortKey", "date"),
            ("sortDirection", "descending"),
            ("includeMovie", "true"),
            ("movieIds", "5"),
        ],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/queue").len(),
        1,
        "GET /api/v3/queue"
    );
}

#[tokio::test]
async fn history_parses_null_and_non_string_data_values() {
    let (server, client) = common::server();
    // Radarr's OpenAPI document types history `data` values as strings; this
    // body holds the numbers and booleans Radarr also sends.
    let fixture = serde_json::json!({
        "page": 2,
        "pageSize": 10,
        "totalRecords": 2,
        "records": [
            {
                "id": 7,
                "eventType": "grabbed",
                "data": {
                    "imdbId": null,
                    "age": 3,
                    "indexer": "example"
                }
            },
            {
                "id": 8,
                "eventType": "downloadFolderImported",
                "data": {
                    "ok": true
                }
            }
        ]
    });
    server.respond(Method::GET, "/api/v3/history", Canned::json(&fixture));

    let result = client
        .history()
        .list(
            radarr_core::client::Paging {
                page: Some(2),
                page_size: Some(10),
                sort_key: Some("date".into()),
                sort_direction: Some(models::SortDirection::Descending),
            },
            radarr_core::client::HistoryQuery {
                movie_ids: vec![common::id(5)],
                include_movie: Some(true),
                ..Default::default()
            },
        )
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<models::Page<models::HistoryResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/history",
        &[
            ("page", "2"),
            ("pageSize", "10"),
            ("sortKey", "date"),
            ("sortDirection", "descending"),
            ("includeMovie", "true"),
            ("movieIds", "5"),
        ],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/history").len(),
        1,
        "GET /api/v3/history"
    );
}

#[tokio::test]
async fn calendar_sends_bounds_and_parses_movies() {
    let (server, client) = common::server();
    let fixture = common::fixture("movie_list/dune_and_heat");
    server.respond(Method::GET, "/api/v3/calendar", Canned::json(&fixture));

    let result = client
        .calendar()
        .list(radarr_core::client::CalendarQuery {
            start: Some("2026-06-25T00:00:00Z".parse().unwrap()),
            end: Some("2026-07-02T00:00:00Z".parse().unwrap()),
            unmonitored: Some(false),
            ..Default::default()
        })
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<Vec<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/calendar",
        &[
            ("start", "2026-06-25T00:00:00+00:00"),
            ("end", "2026-07-02T00:00:00+00:00"),
            ("unmonitored", "false"),
        ],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/calendar").len(),
        1,
        "GET /api/v3/calendar"
    );
}

#[tokio::test]
async fn queue_status_parses_counts() {
    let (server, client) = common::server();
    let fixture = common::fixture("queue_status/mixed");
    server.respond(Method::GET, "/api/v3/queue/status", Canned::json(&fixture));

    let result = client.queue().status().await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<models::QueueStatusResource>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/queue/status", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/queue/status").len(),
        1,
        "GET /api/v3/queue/status"
    );
}

#[tokio::test]
async fn history_movie_parses_records() {
    let (server, client) = common::server();
    let fixture = common::fixture("history_list/two_for_movie");
    server.respond(Method::GET, "/api/v3/history/movie", Canned::json(&fixture));

    let result = client
        .history()
        .for_movie(
            common::id(5),
            radarr_core::client::MovieHistoryQuery {
                include_movie: Some(true),
                ..Default::default()
            },
        )
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<Vec<models::HistoryResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/history/movie",
        &[("movieId", "5"), ("includeMovie", "true")],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/history/movie").len(),
        1,
        "GET /api/v3/history/movie"
    );
}

#[tokio::test]
async fn blocklist_movie_parses_records() {
    let (server, client) = common::server();
    let fixture = common::fixture("blocklist_list/two_for_movie");
    server.respond(
        Method::GET,
        "/api/v3/blocklist/movie",
        Canned::json(&fixture),
    );

    let result = client.blocklist().for_movie(common::id(5)).await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<Vec<models::BlocklistResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/blocklist/movie",
        &[("movieId", "5")],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/blocklist/movie").len(),
        1,
        "GET /api/v3/blocklist/movie"
    );
}

#[tokio::test]
async fn blocklist_parses_records() {
    let (server, client) = common::server();
    let fixture = common::fixture("blocklist_page/second_page");
    server.respond(Method::GET, "/api/v3/blocklist", Canned::json(&fixture));

    let result = client
        .blocklist()
        .list(
            radarr_core::client::Paging {
                page: Some(2),
                page_size: Some(10),
                sort_key: Some("date".into()),
                sort_direction: Some(models::SortDirection::Descending),
            },
            BlocklistQuery::default(),
        )
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<models::Page<models::BlocklistResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/blocklist",
        &[
            ("page", "2"),
            ("pageSize", "10"),
            ("sortKey", "date"),
            ("sortDirection", "descending"),
        ],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/blocklist").len(),
        1,
        "GET /api/v3/blocklist"
    );
}

#[tokio::test]
async fn wanted_missing_parses_records() {
    let (server, client) = common::server();
    let fixture = common::fixture("movie_page/second_page");
    server.respond(
        Method::GET,
        "/api/v3/wanted/missing",
        Canned::json(&fixture),
    );

    let result = client
        .wanted()
        .missing(
            radarr_core::client::Paging {
                page: Some(2),
                page_size: Some(10),
                sort_key: Some("date".into()),
                sort_direction: Some(models::SortDirection::Descending),
            },
            radarr_core::client::WantedQuery {
                monitored: Some(false),
            },
        )
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<models::Page<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/wanted/missing",
        &[
            ("page", "2"),
            ("pageSize", "10"),
            ("sortKey", "date"),
            ("sortDirection", "descending"),
            ("monitored", "false"),
        ],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/wanted/missing").len(),
        1,
        "GET /api/v3/wanted/missing"
    );
}

#[tokio::test]
async fn wanted_cutoff_parses_records() {
    let (server, client) = common::server();
    let fixture = common::fixture("movie_page/second_page");
    server.respond(Method::GET, "/api/v3/wanted/cutoff", Canned::json(&fixture));

    let result = client
        .wanted()
        .cutoff(
            radarr_core::client::Paging {
                page: Some(2),
                page_size: Some(10),
                sort_key: Some("date".into()),
                sort_direction: Some(models::SortDirection::Descending),
            },
            radarr_core::client::WantedQuery {
                monitored: Some(true),
            },
        )
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<models::Page<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/wanted/cutoff",
        &[
            ("page", "2"),
            ("pageSize", "10"),
            ("sortKey", "date"),
            ("sortDirection", "descending"),
            ("monitored", "true"),
        ],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/wanted/cutoff").len(),
        1,
        "GET /api/v3/wanted/cutoff"
    );
}

#[tokio::test]
async fn queue_remove_sends_delete_with_flags() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/queue/7", Canned::ok());

    let result = client
        .queue()
        .delete(
            common::id(7),
            QueueRemoval {
                remove_from_client: true,
                blocklist: false,
                skip_redownload: false,
                change_category: None,
            },
        )
        .await;
    assert!(result.is_ok(), "{result:?}");
    common::assert_query(
        &server,
        "DELETE",
        "/api/v3/queue/7",
        &[
            ("removeFromClient", "true"),
            ("blocklist", "false"),
            ("skipRedownload", "false"),
        ],
    );
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/queue/7").len(),
        1,
        "DELETE /api/v3/queue/7"
    );
}

#[tokio::test]
async fn queue_remove_bulk_sends_ids_and_flags() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({"ids":[7,3]});
    server.respond(Method::DELETE, "/api/v3/queue/bulk", Canned::ok());

    let result = client
        .queue()
        .bulk_delete(
            vec![common::id(7), common::id(3)],
            QueueRemoval {
                remove_from_client: false,
                blocklist: true,
                skip_redownload: true,
                change_category: None,
            },
        )
        .await;
    assert!(result.is_ok(), "{result:?}");
    common::assert_query(
        &server,
        "DELETE",
        "/api/v3/queue/bulk",
        &[
            ("removeFromClient", "false"),
            ("blocklist", "true"),
            ("skipRedownload", "true"),
        ],
    );
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/queue/bulk")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "DELETE /api/v3/queue/bulk"
    );
}

#[tokio::test]
async fn queue_grab_sends_post() {
    let (server, client) = common::server();
    server.respond(Method::POST, "/api/v3/queue/grab/7", Canned::ok());

    let result = client.queue().grab(common::id(7)).await;
    assert!(result.is_ok(), "{result:?}");
    common::assert_query(&server, "POST", "/api/v3/queue/grab/7", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::POST, "/api/v3/queue/grab/7").len(),
        1,
        "POST /api/v3/queue/grab/7"
    );
}

#[tokio::test]
async fn queue_grab_bulk_sends_ids() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({"ids":[7,3]});
    server.respond(Method::POST, "/api/v3/queue/grab/bulk", Canned::ok());

    let result = client
        .queue()
        .bulk_grab(vec![common::id(7), common::id(3)])
        .await;
    assert!(result.is_ok(), "{result:?}");
    common::assert_query(&server, "POST", "/api/v3/queue/grab/bulk", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::POST, "/api/v3/queue/grab/bulk")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "POST /api/v3/queue/grab/bulk"
    );
}

#[tokio::test]
async fn history_retry_sends_post() {
    let (server, client) = common::server();
    server.respond(Method::POST, "/api/v3/history/failed/7", Canned::ok());

    let result = client.history().retry(common::id(7)).await;
    assert!(result.is_ok(), "{result:?}");
    common::assert_query(&server, "POST", "/api/v3/history/failed/7", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::POST, "/api/v3/history/failed/7").len(),
        1,
        "POST /api/v3/history/failed/7"
    );
}

#[tokio::test]
async fn blocklist_remove_sends_delete() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/blocklist/7", Canned::ok());

    let result = client.blocklist().delete(common::id(7)).await;
    assert!(result.is_ok(), "{result:?}");
    common::assert_query(&server, "DELETE", "/api/v3/blocklist/7", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/blocklist/7").len(),
        1,
        "DELETE /api/v3/blocklist/7"
    );
}

#[tokio::test]
async fn blocklist_clear_collects_then_bulk_deletes() {
    let (server, client) = common::server();
    // One page of two blocklist records.
    server.respond(
        Method::GET,
        "/api/v3/blocklist",
        Canned::json(&serde_json::json!({
            "page": 1,
            "pageSize": 250,
            "totalRecords": 999,
            "records": [{"id": 11}, {"id": 12}]
        })),
    );
    let expected_body_1 = serde_json::json!({"ids": [11, 12]});
    server.respond(Method::DELETE, "/api/v3/blocklist/bulk", Canned::ok());

    let cleared = client.blocklist().clear().await.unwrap();
    assert_eq!(cleared, 2);
    common::assert_query(
        &server,
        "GET",
        "/api/v3/blocklist",
        &[("page", "1"), ("pageSize", "250")],
    );
    common::assert_query(&server, "DELETE", "/api/v3/blocklist/bulk", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/blocklist").len(),
        1,
        "GET /api/v3/blocklist"
    );
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/blocklist/bulk")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "DELETE /api/v3/blocklist/bulk"
    );
}

#[tokio::test]
async fn blocklist_clear_pages_through_multiple_pages() {
    let (server, client) = common::server();
    // Page 1: full page of 250 records.
    let page1: Vec<_> = (1..=250).map(|i| serde_json::json!({"id": i})).collect();
    server.respond(
        Method::GET,
        "/api/v3/blocklist",
        Canned::json(&serde_json::json!({
            "page": 1,
            "pageSize": 250,
            "records": page1
        })),
    );
    // Page 2: short page with the remaining 2 records.
    server.respond(
        Method::GET,
        "/api/v3/blocklist",
        Canned::json(&common::fixture("blocklist_page/final_short_page")),
    );
    let expected_body_1 = serde_json::json!({"ids": (1..=252).collect::<Vec<_>>()});
    server.respond(Method::DELETE, "/api/v3/blocklist/bulk", Canned::ok());

    let cleared = client.blocklist().clear().await.unwrap();
    assert_eq!(cleared, 252);
    common::assert_query(&server, "DELETE", "/api/v3/blocklist/bulk", &[]);
    let queries: Vec<_> = server
        .requests()
        .iter()
        .filter(|r| r.method() == Method::GET)
        .map(|r| r.query().to_vec())
        .collect();
    assert_eq!(
        queries,
        vec![
            vec![
                ("page".to_string(), "1".to_string()),
                ("pageSize".to_string(), "250".to_string())
            ],
            vec![
                ("page".to_string(), "2".to_string()),
                ("pageSize".to_string(), "250".to_string())
            ],
        ]
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/blocklist")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "page" && value == "1"))
            .count(),
        1,
        "GET /api/v3/blocklist"
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/blocklist")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "page" && value == "2"))
            .count(),
        1,
        "GET /api/v3/blocklist"
    );
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/blocklist/bulk")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "DELETE /api/v3/blocklist/bulk"
    );
}

#[tokio::test]
async fn calendar_omits_optional_queries() {
    let (server, client) = common::server();
    let fixture = common::fixture("movie_list/two_ids");
    server.respond(Method::GET, "/api/v3/calendar", Canned::json(&fixture));

    let result = client
        .calendar()
        .list(radarr_core::client::CalendarQuery {
            unmonitored: Some(true),
            ..Default::default()
        })
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<Vec<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/calendar",
        &[("unmonitored", "true")],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/calendar").len(),
        1,
        "GET /api/v3/calendar"
    );
}

#[tokio::test]
async fn queue_omits_optional_queries() {
    let (server, client) = common::server();
    let fixture = common::fixture("queue_page/two_ids");
    server.respond(Method::GET, "/api/v3/queue", Canned::json(&fixture));

    let result = client
        .queue()
        .list(
            radarr_core::client::Paging::default(),
            radarr_core::client::QueueQuery {
                include_movie: Some(true),
                ..Default::default()
            },
        )
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<models::Page<models::QueueResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/queue", &[("includeMovie", "true")]);
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/queue").len(),
        1,
        "GET /api/v3/queue"
    );
}

#[tokio::test]
async fn history_omits_optional_queries() {
    let (server, client) = common::server();
    let fixture = common::fixture("history_page/two_ids");
    server.respond(Method::GET, "/api/v3/history", Canned::json(&fixture));

    let result = client
        .history()
        .list(
            radarr_core::client::Paging::default(),
            radarr_core::client::HistoryQuery {
                include_movie: Some(true),
                ..Default::default()
            },
        )
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<models::Page<models::HistoryResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/history",
        &[("includeMovie", "true")],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/history").len(),
        1,
        "GET /api/v3/history"
    );
}

#[tokio::test]
async fn blocklist_omits_optional_queries() {
    let (server, client) = common::server();
    let fixture = common::fixture("blocklist_page/two_ids");
    server.respond(Method::GET, "/api/v3/blocklist", Canned::json(&fixture));

    let result = client
        .blocklist()
        .list(
            radarr_core::client::Paging::default(),
            BlocklistQuery::default(),
        )
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<models::Page<models::BlocklistResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/blocklist", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/blocklist").len(),
        1,
        "GET /api/v3/blocklist"
    );
}

#[tokio::test]
async fn wanted_missing_omits_optional_queries() {
    let (server, client) = common::server();
    let fixture = common::fixture("movie_page/two_ids");
    server.respond(
        Method::GET,
        "/api/v3/wanted/missing",
        Canned::json(&fixture),
    );

    let result = client
        .wanted()
        .missing(
            radarr_core::client::Paging::default(),
            radarr_core::client::WantedQuery::default(),
        )
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<models::Page<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/wanted/missing", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/wanted/missing").len(),
        1,
        "GET /api/v3/wanted/missing"
    );
}

#[tokio::test]
async fn wanted_cutoff_omits_optional_queries() {
    let (server, client) = common::server();
    let fixture = common::fixture("movie_page/two_ids");
    server.respond(Method::GET, "/api/v3/wanted/cutoff", Canned::json(&fixture));

    let result = client
        .wanted()
        .cutoff(
            radarr_core::client::Paging::default(),
            radarr_core::client::WantedQuery::default(),
        )
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<models::Page<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/wanted/cutoff", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/wanted/cutoff").len(),
        1,
        "GET /api/v3/wanted/cutoff"
    );
}

#[tokio::test]
async fn queue_remove_sends_opposite_flags() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/queue/7", Canned::ok());

    let result = client
        .queue()
        .delete(
            common::id(7),
            QueueRemoval {
                remove_from_client: false,
                blocklist: true,
                skip_redownload: true,
                change_category: None,
            },
        )
        .await;
    assert!(result.is_ok(), "{result:?}");
    common::assert_query(
        &server,
        "DELETE",
        "/api/v3/queue/7",
        &[
            ("removeFromClient", "false"),
            ("blocklist", "true"),
            ("skipRedownload", "true"),
        ],
    );
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/queue/7").len(),
        1,
        "DELETE /api/v3/queue/7"
    );
}

#[tokio::test]
async fn queue_remove_bulk_sends_opposite_flags() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({"ids": [7, 3]});
    server.respond(Method::DELETE, "/api/v3/queue/bulk", Canned::ok());

    let result = client
        .queue()
        .bulk_delete(
            vec![common::id(7), common::id(3)],
            QueueRemoval {
                remove_from_client: true,
                blocklist: false,
                skip_redownload: false,
                change_category: None,
            },
        )
        .await;
    assert!(result.is_ok(), "{result:?}");
    common::assert_query(
        &server,
        "DELETE",
        "/api/v3/queue/bulk",
        &[
            ("removeFromClient", "true"),
            ("blocklist", "false"),
            ("skipRedownload", "false"),
        ],
    );
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/queue/bulk")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "DELETE /api/v3/queue/bulk"
    );
}

#[tokio::test]
async fn blocklist_clear_empty_page_skips_delete() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/blocklist",
        Canned::json(&common::fixture("blocklist_page/empty_first_page")),
    );
    server.respond(Method::DELETE, "/api/v3/blocklist/bulk", Canned::ok());

    let result = client.blocklist().clear().await;
    assert_eq!(result.unwrap(), 0);
    common::assert_query(
        &server,
        "GET",
        "/api/v3/blocklist",
        &[("page", "1"), ("pageSize", "250")],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/blocklist").len(),
        1,
        "GET /api/v3/blocklist"
    );
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/blocklist/bulk").len(),
        0,
        "DELETE /api/v3/blocklist/bulk"
    );
}

#[tokio::test]
async fn blocklist_clear_full_final_page_stops_at_total() {
    let (server, client) = common::server();
    let records: Vec<_> = (1..=250).map(|id| serde_json::json!({"id": id})).collect();
    server.respond(
        Method::GET,
        "/api/v3/blocklist",
        Canned::json(&serde_json::json!({
            "page": 1, "pageSize": 250, "totalRecords": 250, "records": records
        })),
    );
    server.respond(
        Method::GET,
        "/api/v3/blocklist",
        Canned::json(&serde_json::json!({"records": []})),
    );
    let expected_body_1 = serde_json::json!({"ids": (1..=250).collect::<Vec<_>>()});
    server.respond(Method::DELETE, "/api/v3/blocklist/bulk", Canned::ok());

    let result = client.blocklist().clear().await;
    assert_eq!(result.unwrap(), 250);
    common::assert_query(
        &server,
        "GET",
        "/api/v3/blocklist",
        &[("page", "1"), ("pageSize", "250")],
    );
    common::assert_query(&server, "DELETE", "/api/v3/blocklist/bulk", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/blocklist")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "page" && value == "1"))
            .count(),
        1,
        "GET /api/v3/blocklist"
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/blocklist")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "page" && value == "2"))
            .count(),
        0,
        "GET /api/v3/blocklist"
    );
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/blocklist/bulk")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "DELETE /api/v3/blocklist/bulk"
    );
}

#[tokio::test]
async fn command_list_parses_resources() {
    let (server, client) = common::server();
    let fixture = common::fixture("command_list/rss_sync_and_backup");
    server.respond(Method::GET, "/api/v3/command", Canned::json(&fixture));

    let cmds = client.commands().list().await.unwrap();
    assert_eq!(cmds.len(), 2);
    assert_eq!(cmds[0].id, Some(common::id(1)));
    assert_eq!(
        cmds,
        serde_json::from_value::<Vec<models::CommandResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/command", &[]);
}

#[tokio::test]
async fn command_cancel_sends_delete() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/command/42", Canned::ok());

    client.commands().cancel(common::id(42)).await.unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/command/42", &[]);
}

#[tokio::test]
async fn command_movies_search_posts_name_and_movie_ids() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({ "name": "MoviesSearch", "movieIds": [1, 2] });
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&serde_json::json!({
            "id": 9, "name": "MoviesSearch", "status": "queued"
        })),
    );

    let cmd = client
        .commands()
        .movies_search(vec![common::id(1), common::id(2)])
        .await
        .unwrap();
    assert_eq!(cmd.id, Some(common::id(9)));
    assert_eq!(cmd.name, Some("MoviesSearch".to_owned()));
    assert_eq!(cmd.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/command")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/command"
    );
}

#[tokio::test]
async fn command_rescan_movie_posts_singular_movie_id() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({ "name": "RescanMovie", "movieId": 5 });
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&serde_json::json!({
            "id": 3, "name": "RescanMovie", "status": "queued"
        })),
    );

    let cmd = client
        .commands()
        .rescan_movie(Some(common::id(5)))
        .await
        .unwrap();
    assert_eq!(cmd.id, Some(common::id(3)));
    assert_eq!(cmd.name, Some("RescanMovie".to_owned()));
    assert_eq!(cmd.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/command")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/command"
    );
}

#[tokio::test]
async fn command_refresh_movie_omits_movie_ids_when_none() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({ "name": "RefreshMovie" });
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&serde_json::json!({
            "id": 4, "name": "RefreshMovie", "status": "queued"
        })),
    );

    let cmd = client.commands().refresh_movie(None).await.unwrap();
    assert_eq!(cmd.id, Some(common::id(4)));
    assert_eq!(cmd.name, Some("RefreshMovie".to_owned()));
    assert_eq!(cmd.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/command")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/command"
    );
}

#[tokio::test]
async fn command_get_parses_resource() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/command/7",
        Canned::json(&serde_json::json!({
            "id": 7, "name": "RssSync", "status": "completed"
        })),
    );

    let cmd = client.commands().get(common::id(7)).await.unwrap();
    assert_eq!(cmd.id, Some(common::id(7)));
    assert_eq!(cmd.name, Some("RssSync".to_owned()));
    assert_eq!(cmd.status, Some(models::CommandStatus::Completed));
    common::assert_query(&server, "GET", "/api/v3/command/7", &[]);
}

#[tokio::test]
async fn command_rescan_movie_omits_movie_id_when_none() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({ "name": "RescanMovie" });
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&serde_json::json!({
            "id": 8, "name": "RescanMovie", "status": "queued"
        })),
    );

    let cmd = client.commands().rescan_movie(None).await.unwrap();
    assert_eq!(cmd.id, Some(common::id(8)));
    assert_eq!(cmd.name, Some("RescanMovie".to_owned()));
    assert_eq!(cmd.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/command")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/command"
    );
}

#[tokio::test]
async fn release_search_sends_movie_id() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/release",
        Canned::json(&common::fixture("release_list/heat_2160p")),
    );

    let releases = client.releases().search(common::id(5)).await.unwrap();
    common::assert_query(&server, "GET", "/api/v3/release", &[("movieId", "5")]);
    assert_eq!(releases.len(), 1);
    assert_eq!(releases[0].indexer_id, Some(common::id(2)));
    assert_ne!(
        common::sent_to(&server, &Method::GET, "/api/v3/release")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "movieId" && value == "5"))
            .count(),
        0,
        "GET /api/v3/release"
    );
}

#[tokio::test]
async fn release_search_types_history_grabbed_and_failed() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/release",
        Canned::json(&serde_json::json!([
            {
                "guid": "abc",
                "title": "Heat.1995.2160p",
                "indexerId": 2,
                "indexer": "Nyaa",
                "history": {"grabbed": "2026-06-25T18:30:00Z", "failed": null}
            }
        ])),
    );

    let releases = client.releases().search(common::id(5)).await.unwrap();
    common::assert_query(&server, "GET", "/api/v3/release", &[("movieId", "5")]);
    let release = &releases[0];
    let history = release.history.as_ref().unwrap();
    let grabbed = "2026-06-25T18:30:00Z".parse().unwrap();
    assert_eq!(history.grabbed, Some(grabbed));
    assert_eq!(history.failed, None);
    assert!(history.extra.is_empty());
    assert!(release.extra.get("history").is_none());
    assert_ne!(
        common::sent_to(&server, &Method::GET, "/api/v3/release")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "movieId" && value == "5"))
            .count(),
        0,
        "GET /api/v3/release"
    );
}

#[tokio::test]
async fn release_grab_posts_guid_and_indexer() {
    let (server, client) = common::server();
    let fixture =
        serde_json::json!({"guid":"abc","indexerId":2,"approved":false,"rejected":false,"size":0});
    let expected_body_1 = serde_json::json!({ "guid": "abc", "indexerId": 2 });
    server.respond(Method::POST, "/api/v3/release", Canned::json(&fixture));

    let result = client
        .releases()
        .grab("abc".to_string(), common::id(2))
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<models::ReleaseResource>(fixture).unwrap()
    );
    common::assert_query(&server, "POST", "/api/v3/release", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/release")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/release"
    );
}

#[tokio::test]
async fn release_grab_empty_body_is_decode_error() {
    let (server, client) = common::server();
    server.respond(Method::POST, "/api/v3/release", Canned::ok());
    let result = client
        .releases()
        .grab("abc".to_string(), common::id(2))
        .await;
    assert!(
        matches!(result, Err(Error::Deserialization { .. })),
        "{result:?}"
    );
}

#[tokio::test]
async fn indexers_list_parses_collection() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer",
        Canned::json(&common::fixture("indexer_list/newznab_and_rarbg")),
    );

    let indexers = client.providers::<Indexer>().list().await.unwrap();
    assert_eq!(
        indexers,
        serde_json::from_value::<Vec<models::IndexerResource>>(serde_json::json!([
            {"id": 1, "name": "Newznab", "implementation": "Newznab", "protocol": "usenet"},
            {"id": 2, "name": "Rarbg", "implementation": "Torznab", "protocol": "torrent"}
        ]))
        .unwrap()
    );
    assert_eq!(indexers.len(), 2);
    assert_eq!(indexers[0].name, Some("Newznab".to_string()));
    common::assert_query(&server, "GET", "/api/v3/indexer", &[]);
}

#[tokio::test]
async fn indexer_get_stays_faithful_to_raw_secret() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/1",
        Canned::json(&common::fixture("indexer/raw_secret")),
    );

    let indexer = client
        .providers::<Indexer>()
        .get(common::id(1))
        .await
        .unwrap();
    assert_eq!(
        indexer,
        serde_json::from_value::<models::IndexerResource>(serde_json::json!({
            "id": 1,
            "name": "Newznab",
            "fields": [{"name": "apiKey", "value": "secret", "privacy": "apiKey"}]
        }))
        .unwrap()
    );
    // Reads return the raw secret; redaction happens when a value is shown.
    let fields = indexer.fields.unwrap();
    assert_eq!(fields[0].value, Some(serde_json::json!("secret")));
    common::assert_query(&server, "GET", "/api/v3/indexer/1", &[]);
}

#[tokio::test]
async fn download_clients_list_parses_collection() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/downloadclient",
        Canned::json(&common::fixture(
            "download_client_list/transmission_and_sabnzbd",
        )),
    );

    let clients = client.providers::<DownloadClient>().list().await.unwrap();
    assert_eq!(
        clients,
        serde_json::from_value::<Vec<models::DownloadClientResource>>(serde_json::json!([
            {"id": 8, "name": "z-client", "implementation": "Transmission", "protocol": "torrent"},
            {"id": 1, "name": "sab", "implementation": "Sabnzbd", "protocol": "usenet"}
        ]))
        .unwrap()
    );
    assert_eq!(clients.len(), 2);
    assert_eq!(clients[1].name, Some("sab".to_string()));
    common::assert_query(&server, "GET", "/api/v3/downloadclient", &[]);
}

#[tokio::test]
async fn indexer_schema_parses_templates() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/schema",
        Canned::json(&common::fixture("indexer_list/schema_templates")),
    );

    let templates = client.providers::<Indexer>().schema().await.unwrap();
    assert_eq!(templates, serde_json::from_value::<Vec<models::IndexerResource>>(serde_json::json!([
            {"implementation": "Newznab", "configContract": "NewznabSettings", "protocol": "usenet"},
            {"implementation": "Torznab", "configContract": "TorznabSettings", "protocol": "torrent"}
        ])).unwrap());
    assert_eq!(templates.len(), 2);
    assert_eq!(templates[0].implementation, Some("Newznab".to_string()));
    common::assert_query(&server, "GET", "/api/v3/indexer/schema", &[]);
}

#[tokio::test]
async fn indexer_delete_issues_delete() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/indexer/7", Canned::ok());

    client
        .providers::<Indexer>()
        .delete(common::id(7))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/indexer/7", &[]);
}

#[tokio::test]
async fn indexer_test_valid_returns_ok() {
    let (server, client) = common::server();
    // Testing an indexer fetches it first, then POSTs it to /test.
    server.respond(
        Method::GET,
        "/api/v3/indexer/1",
        Canned::json(&serde_json::json!({"id": 1, "name": "Newznab"})),
    );
    let expected_body_1 = serde_json::json!({"id": 1, "name": "Newznab"});
    server.respond(Method::POST, "/api/v3/indexer/test", Canned::ok());

    let result = client
        .providers::<Indexer>()
        .test(common::id(1))
        .await
        .unwrap();
    assert!(result.is_valid);
    assert_eq!(
        result.validation_failures,
        [] as [radarr_core::client::ProviderValidationFailure; 0]
    );
    assert_eq!(
        result,
        radarr_core::client::ProviderTestResult {
            is_valid: true,
            validation_failures: vec![]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/indexer/1", &[]);
    common::assert_query(&server, "POST", "/api/v3/indexer/test", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/indexer/test")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/indexer/test"
    );
}

#[tokio::test]
async fn indexer_test_invalid_parses_validation_failures() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/2",
        Canned::json(&serde_json::json!({"id": 2, "name": "Bad"})),
    );
    let expected_body_1 = serde_json::json!({"id": 2, "name": "Bad"});
    // `isWarning` is not in Radarr's OpenAPI document; Radarr sends it and the
    // decode reads it.
    server.respond(Method::POST, "/api/v3/indexer/test", Canned::status(400).with_json(&serde_json::json!([
            {"propertyName": "url", "errorMessage": "Check URL", "severity": "warning", "isWarning": true},
            {"propertyName": "apiKey", "errorMessage": "Unable to connect", "severity": "error"}
        ])));

    let result = client
        .providers::<Indexer>()
        .test(common::id(2))
        .await
        .unwrap();
    assert!(!result.is_valid);
    assert_eq!(result.validation_failures.len(), 2);
    assert_eq!(result.validation_failures[1].property_name, "apiKey");
    assert_eq!(
        result.validation_failures[1].error_message,
        "Unable to connect"
    );
    assert_eq!(
        result,
        radarr_core::client::ProviderTestResult {
            is_valid: false,
            validation_failures: vec![
                radarr_core::client::ProviderValidationFailure {
                    property_name: "url".to_string(),
                    error_message: "Check URL".to_string(),
                    severity: "warning".to_string(),
                    is_warning: true
                },
                radarr_core::client::ProviderValidationFailure {
                    property_name: "apiKey".to_string(),
                    error_message: "Unable to connect".to_string(),
                    severity: "error".to_string(),
                    is_warning: false
                }
            ]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/indexer/2", &[]);
    common::assert_query(&server, "POST", "/api/v3/indexer/test", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/indexer/test")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/indexer/test"
    );
}

#[tokio::test]
async fn an_oversized_provider_test_failure_body_is_an_api_error() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/2",
        Canned::json(&serde_json::json!({"id": 2, "name": "Bad"})),
    );
    let failure = serde_json::json!({"propertyName": "url", "errorMessage": "x".repeat(512)});
    let failures = serde_json::Value::Array(vec![failure; 32]);
    server.respond(
        Method::POST,
        "/api/v3/indexer/test",
        Canned::status(400).with_json(&failures),
    );

    let error = client
        .providers::<Indexer>()
        .test(common::id(2))
        .await
        .unwrap_err();
    let Error::Api(api) = error else {
        panic!("expected an API error, got {error:?}");
    };
    assert_eq!(api.status(), 400);
    assert_eq!(
        api.message(),
        "upstream error response exceeded the 8192-byte limit"
    );
}

#[tokio::test]
async fn a_provider_test_failure_body_of_exactly_the_cap_is_read() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/2",
        Canned::json(&serde_json::json!({"id": 2, "name": "Bad"})),
    );
    let empty = serde_json::json!([{"propertyName": "url", "errorMessage": ""}]);
    let message = "x".repeat(8192 - empty.to_string().len());
    let failures = serde_json::json!([{"propertyName": "url", "errorMessage": message}]);
    assert_eq!(failures.to_string().len(), 8192);
    server.respond(
        Method::POST,
        "/api/v3/indexer/test",
        Canned::status(400).body(failures.to_string()),
    );

    let result = client
        .providers::<Indexer>()
        .test(common::id(2))
        .await
        .unwrap();
    assert!(!result.is_valid);
    assert_eq!(result.validation_failures[0].error_message, message);
}

#[tokio::test]
async fn download_client_testall_parses_per_provider_results() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::json(&common::fixture("provider_test_all/two_valid")),
    );
    server.respond(
        Method::GET,
        "/api/v3/downloadclient",
        Canned::json(&common::fixture(
            "download_client_list/sabnzbd_and_qbittorrent",
        )),
    );

    let results = client
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].name, "SABnzbd");
    assert_eq!(results[1].name, "qBittorrent");
    assert!(results[0].is_valid);
    assert!(results[1].is_valid);

    assert_eq!(
        results,
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(1),
                name: "SABnzbd".to_string(),
                is_valid: true,
                validation_failures: vec![]
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(2),
                name: "qBittorrent".to_string(),
                is_valid: true,
                validation_failures: vec![]
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/downloadclient", &[]);
}

#[tokio::test]
async fn download_client_testall_400_with_results_returns_per_provider_results() {
    let (server, client) = common::server();
    server.respond(Method::POST, "/api/v3/downloadclient/testall", Canned::status(400).with_json(&serde_json::json!([
            {"id": 1, "isValid": true, "validationFailures": []},
            {"id": 2, "isValid": false, "validationFailures": [
                {"propertyName": "Host", "errorMessage": "Unable to connect to qBittorrent", "severity": "error"}
            ]}
        ])));
    server.respond(
        Method::GET,
        "/api/v3/downloadclient",
        Canned::json(&common::fixture(
            "download_client_list/sabnzbd_and_qbittorrent",
        )),
    );

    let results = client
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(results.len(), 2);
    assert!(results[0].is_valid);
    assert_eq!(results[1].name, "qBittorrent");
    assert!(!results[1].is_valid);
    assert_eq!(results[1].validation_failures[0].property_name, "Host");
    assert_eq!(results[1].validation_failures[0].severity, "error");
    assert!(!results[1].validation_failures[0].is_warning);

    assert_eq!(
        results,
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(1),
                name: "SABnzbd".to_string(),
                is_valid: true,
                validation_failures: vec![]
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(2),
                name: "qBittorrent".to_string(),
                is_valid: false,
                validation_failures: vec![radarr_core::client::ProviderValidationFailure {
                    property_name: "Host".to_string(),
                    error_message: "Unable to connect to qBittorrent".to_string(),
                    severity: "error".to_string(),
                    is_warning: false
                }]
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/downloadclient", &[]);
}

#[tokio::test]
async fn provider_testall_400_without_results_array_is_api_error() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::status(400).with_json(&serde_json::json!({"message": "boom"})),
    );

    let err = client
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("expected Error::Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    assert!(message.contains("boom"));
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
}

#[tokio::test]
async fn provider_testall_400_with_non_results_array_is_api_error() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::status(400).with_json(&serde_json::json!([
            {"propertyName": "Name", "errorMessage": "Should be unique"}
        ])),
    );

    let err = client
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("expected Error::Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    assert!(message.contains("Should be unique"));
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
}

#[tokio::test]
async fn provider_testall_parses_null_failures_severity_and_is_warning() {
    let (server, client) = common::server();
    // `isWarning` is not in Radarr's OpenAPI document; Radarr sends it and the
    // decode reads it.
    server.respond(Method::POST, "/api/v3/downloadclient/testall", Canned::status(400).with_json(&serde_json::json!([
            {"id": 1, "isValid": true, "validationFailures": null},
            {"id": 2, "isValid": false, "validationFailures": [
                {"propertyName": "Category", "errorMessage": "Category does not exist", "severity": "warning", "isWarning": true},
                {"propertyName": "Host", "errorMessage": "Unable to connect"}
            ]}
        ])));
    server.respond(
        Method::GET,
        "/api/v3/downloadclient",
        Canned::json(&common::fixture(
            "download_client_list/sabnzbd_and_qbittorrent",
        )),
    );

    let results = client
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(
        results[0].validation_failures,
        [] as [radarr_core::client::ProviderValidationFailure; 0]
    );
    let failures = &results[1].validation_failures;
    assert_eq!(failures.len(), 2);
    assert_eq!(failures[0].severity, "warning");
    assert!(failures[0].is_warning);
    assert_eq!(failures[1].severity, "");
    assert!(!failures[1].is_warning);

    assert_eq!(
        results,
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(1),
                name: "SABnzbd".to_string(),
                is_valid: true,
                validation_failures: vec![]
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(2),
                name: "qBittorrent".to_string(),
                is_valid: false,
                validation_failures: vec![
                    radarr_core::client::ProviderValidationFailure {
                        property_name: "Category".to_string(),
                        error_message: "Category does not exist".to_string(),
                        severity: "warning".to_string(),
                        is_warning: true
                    },
                    radarr_core::client::ProviderValidationFailure {
                        property_name: "Host".to_string(),
                        error_message: "Unable to connect".to_string(),
                        severity: String::new(),
                        is_warning: false
                    }
                ]
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/downloadclient", &[]);
}

#[tokio::test]
async fn provider_testall_reads_is_warning_from_custom_state() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::status(400).with_json(&serde_json::json!([
            {"id": 2, "isValid": false, "validationFailures": [
                {
                    "propertyName": "TvCategory",
                    "errorMessage": "Category does not exist",
                    "severity": "error",
                    "customState": {"isWarning": true}
                },
                {
                    "propertyName": "Host",
                    "errorMessage": "Unable to connect",
                    "severity": "error",
                    "customState": null
                }
            ]}
        ])),
    );
    server.respond(
        Method::GET,
        "/api/v3/downloadclient",
        Canned::json(&serde_json::json!([
            {"id": 2, "name": "qBittorrent"}
        ])),
    );

    let results = client
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    let failures = &results[0].validation_failures;
    assert_eq!(failures[0].severity, "error");
    assert!(failures[0].is_warning);
    assert_eq!(failures[1].severity, "error");
    assert!(!failures[1].is_warning);

    assert_eq!(
        results,
        vec![radarr_core::client::ProviderTestAllResult {
            id: common::id(2),
            name: "qBittorrent".to_string(),
            is_valid: false,
            validation_failures: vec![
                radarr_core::client::ProviderValidationFailure {
                    property_name: "TvCategory".to_string(),
                    error_message: "Category does not exist".to_string(),
                    severity: "error".to_string(),
                    is_warning: true
                },
                radarr_core::client::ProviderValidationFailure {
                    property_name: "Host".to_string(),
                    error_message: "Unable to connect".to_string(),
                    severity: "error".to_string(),
                    is_warning: false
                }
            ]
        }]
    );
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/downloadclient", &[]);
}

#[tokio::test]
async fn indexer_testall_backfills_names_from_indexer_list() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/indexer/testall",
        Canned::json(&serde_json::json!([
            {"id": 4, "isValid": true, "validationFailures": []},
            {"id": 9, "isValid": true, "validationFailures": []}
        ])),
    );
    server.respond(
        Method::GET,
        "/api/v3/indexer",
        Canned::json(&serde_json::json!([
            {"id": 4, "name": "NZBgeek"}
        ])),
    );

    let results = client.providers::<Indexer>().test_all().await.unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].name, "NZBgeek");
    assert_eq!(results[1].name, ""); // id not in the list stays blank

    assert_eq!(
        results,
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(4),
                name: "NZBgeek".to_string(),
                is_valid: true,
                validation_failures: vec![]
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(9),
                name: String::new(),
                is_valid: true,
                validation_failures: vec![]
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/indexer/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/indexer", &[]);
}

#[tokio::test]
async fn provider_test_429_maps_to_rate_limited() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/1",
        Canned::json(&serde_json::json!({"id": 1})),
    );
    let expected_body_1 = serde_json::json!({"id": 1});
    server.respond(Method::POST, "/api/v3/indexer/test", Canned::status(429));

    let err = client
        .providers::<Indexer>()
        .test(common::id(1))
        .await
        .unwrap_err();
    assert!(matches!(err, Error::RateLimited { .. }));
    common::assert_query(&server, "GET", "/api/v3/indexer/1", &[]);
    common::assert_query(&server, "POST", "/api/v3/indexer/test", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/indexer/test")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/indexer/test"
    );
}

#[tokio::test]
async fn naming_config_get_parses_singleton() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/config/naming",
        Canned::json(&common::fixture("naming_config/rename_on")),
    );

    let cfg = client.config().get::<config::Naming>().await.unwrap();
    assert_eq!(cfg.id, Some(common::id(1)));
    assert_eq!(cfg.rename_movies, Some(true));
    common::assert_query(&server, "GET", "/api/v3/config/naming", &[]);
}

#[tokio::test]
async fn media_management_config_get_parses_singleton() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/config/mediamanagement",
        Canned::json(&serde_json::json!({
            "id": 1,
            "copyUsingHardlinks": true
        })),
    );

    let cfg = client
        .config()
        .get::<config::MediaManagement>()
        .await
        .unwrap();
    assert_eq!(cfg.id, Some(common::id(1)));
    assert_eq!(cfg.copy_using_hardlinks, Some(true));
    common::assert_query(&server, "GET", "/api/v3/config/mediamanagement", &[]);
}

#[tokio::test]
async fn naming_config_set_round_trips() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({"id": 1, "renameMovies": true});
    server.respond(
        Method::PUT,
        "/api/v3/config/naming/1",
        Canned::json(&serde_json::json!({
            "id": 1,
            "renameMovies": false,
            "standardMovieFormat": "{Movie Title}"
        })),
    );

    let cfg: models::NamingConfigResource =
        serde_json::from_value(serde_json::json!({ "id": 1, "renameMovies": true })).unwrap();
    let updated = client.config().set::<config::Naming>(cfg).await.unwrap();
    assert_eq!(updated.id, Some(common::id(1)));
    assert_eq!(updated.rename_movies, Some(false));
    common::assert_query(&server, "PUT", "/api/v3/config/naming/1", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::PUT, "/api/v3/config/naming/1")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "PUT /api/v3/config/naming/1"
    );
}

#[tokio::test]
async fn naming_config_set_without_id_makes_no_request() {
    let (server, client) = common::server();
    // The id guard rejects the body before any request.
    server.fallback(Canned::ok());

    let cfg: models::NamingConfigResource =
        serde_json::from_value(serde_json::json!({ "renameMovies": true })).unwrap();
    let err = client
        .config()
        .set::<config::Naming>(cfg)
        .await
        .unwrap_err();
    assert!(matches!(err, Error::InvalidInput { .. }), "{err:?}");
    assert_eq!(
        server
            .requests()
            .into_iter()
            .filter(|request| request.method() == Method::PUT)
            .count(),
        0,
        "no PUT is sent"
    );
}

#[tokio::test]
async fn config_set_validation_error_is_surfaced() {
    let (server, client) = common::server();
    server.respond(
        Method::PUT,
        "/api/v3/config/naming/1",
        Canned::status(400).with_json(&serde_json::json!([
            {"propertyName": "standardMovieFormat", "errorMessage": "invalid token"}
        ])),
    );

    let cfg: models::NamingConfigResource =
        serde_json::from_value(serde_json::json!({ "id": 1 })).unwrap();
    let err = client
        .config()
        .set::<config::Naming>(cfg)
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("expected Error::Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    assert!(message.contains("invalid token"), "got: {message}");
    common::assert_query(&server, "PUT", "/api/v3/config/naming/1", &[]);
}

#[tokio::test]
async fn naming_config_examples_parses_body() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/config/naming/examples",
        Canned::json(&common::fixture("naming_example/heat")),
    );

    let examples = client
        .config()
        .naming_examples(NamingExamplesQuery::default())
        .await
        .unwrap();
    assert_eq!(
        examples.movie_example,
        Some("Heat (1995) Bluray-1080p".to_string())
    );
    assert_eq!(
        examples.movie_folder_example,
        Some("Heat (1995)".to_string())
    );
    assert!(!examples.extra.contains_key("movieExample"));
    assert!(!examples.extra.contains_key("movieFolderExample"));
    common::assert_query(&server, "GET", "/api/v3/config/naming/examples", &[]);
}

#[tokio::test]
async fn quality_definitions_get_parses_collection() {
    let (server, client) = common::server();
    let fixture = common::fixture("quality_definition_list/workprint_and_bluray");
    server.respond(
        Method::GET,
        "/api/v3/qualitydefinition",
        Canned::json(&fixture),
    );

    let defs = client.quality_definitions().list().await.unwrap();
    assert_eq!(
        defs,
        serde_json::from_value::<Vec<models::QualityDefinitionResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/qualitydefinition", &[]);
}

#[tokio::test]
async fn quality_definitions_update_returns_all_definitions() {
    let (server, client) = common::server();
    let input = serde_json::json!([{"id": 1, "minSize": 1.0}]);
    let fixture = serde_json::json!([
        {"id": 7, "title": "Bluray-1080p", "minSize": 5.0},
        {"id": 1, "title": "SDTV", "minSize": 1.0}
    ]);
    let expected_body_1 = input.clone();
    server.respond(
        Method::PUT,
        "/api/v3/qualitydefinition/update",
        Canned::json(&fixture),
    );
    let result = client
        .quality_definitions()
        .bulk_update(serde_json::from_value(input).unwrap())
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::QualityDefinitionResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/qualitydefinition/update", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::PUT, "/api/v3/qualitydefinition/update")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "PUT /api/v3/qualitydefinition/update"
    );
}

#[tokio::test]
async fn custom_formats_get_parses_collection() {
    let (server, client) = common::server();
    let fixture = serde_json::json!([
        {"id": 7, "name": "x265", "specifications": []}
    ]);
    server.respond(Method::GET, "/api/v3/customformat", Canned::json(&fixture));

    let formats = client.custom_formats().list().await.unwrap();
    assert_eq!(
        formats,
        serde_json::from_value::<Vec<models::CustomFormatResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/customformat", &[]);
}

#[tokio::test]
async fn quality_profile_schema_parses_template() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/qualityprofile/schema",
        Canned::json(&serde_json::json!({
            "name": null, "upgradeAllowed": false, "cutoff": 0, "items": []
        })),
    );

    let schema = client.quality_profiles().schema().await.unwrap();
    assert_eq!(schema.upgrade_allowed, Some(false));
    common::assert_query(&server, "GET", "/api/v3/qualityprofile/schema", &[]);
}

#[tokio::test]
async fn custom_format_create_returns_assigned_id() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({
        "name": "Remux Tier", "specifications": []
    });
    server.respond(
        Method::POST,
        "/api/v3/customformat",
        Canned::status(201).with_json(&serde_json::json!({
            "id": 42, "name": "Remux Tier", "specifications": []
        })),
    );

    let cf: models::CustomFormatResource =
        serde_json::from_value(serde_json::json!({ "name": "Remux Tier", "specifications": [] }))
            .unwrap();
    let created = client.custom_formats().create(cf).await.unwrap();
    assert_eq!(created.id, Some(common::id(42)));
    common::assert_query(&server, "POST", "/api/v3/customformat", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/customformat")
            .into_iter()
            .filter(|request| request
                .body()
                .is_some_and(|body| includes(body, &expected_body_1)))
            .count(),
        0,
        "POST /api/v3/customformat"
    );
}

#[tokio::test]
async fn custom_format_update_round_trips() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({
        "id": 42, "name": "Remux Tier v2"
    });
    server.respond(
        Method::PUT,
        "/api/v3/customformat/42",
        Canned::json(&serde_json::json!({
            "id": 42, "name": "Remux Tier v2", "specifications": []
        })),
    );

    let cf: models::CustomFormatResource =
        serde_json::from_value(serde_json::json!({ "id": 42, "name": "Remux Tier v2" })).unwrap();
    let updated = client
        .custom_formats()
        .update(common::id(42), cf)
        .await
        .unwrap();
    assert_eq!(updated.name, Some("Remux Tier v2".to_string()));
    common::assert_query(&server, "PUT", "/api/v3/customformat/42", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::PUT, "/api/v3/customformat/42")
            .into_iter()
            .filter(|request| request
                .body()
                .is_some_and(|body| includes(body, &expected_body_1)))
            .count(),
        0,
        "PUT /api/v3/customformat/42"
    );
}

#[tokio::test]
async fn custom_format_update_puts_the_route_id_in_the_body() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({"id": 42, "name": "no id"});
    server.respond(
        Method::PUT,
        "/api/v3/customformat/42",
        Canned::json(&serde_json::json!({"id": 42})),
    );

    let cf: models::CustomFormatResource =
        serde_json::from_value(serde_json::json!({ "name": "no id" })).unwrap();
    client
        .custom_formats()
        .update(common::id(42), cf)
        .await
        .unwrap();
    assert_eq!(
        common::sent_to(&server, &Method::PUT, "/api/v3/customformat/42")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "PUT /api/v3/customformat/42"
    );
}

#[tokio::test]
async fn quality_profile_update_puts_the_route_id_in_the_body() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({"id": 42, "name": "no id"});
    server.respond(
        Method::PUT,
        "/api/v3/qualityprofile/42",
        Canned::json(&serde_json::json!({"id": 42})),
    );

    let profile: models::QualityProfileResource =
        serde_json::from_value(serde_json::json!({ "name": "no id" })).unwrap();
    client
        .quality_profiles()
        .update(common::id(42), profile)
        .await
        .unwrap();
    assert_eq!(
        common::sent_to(&server, &Method::PUT, "/api/v3/qualityprofile/42")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "PUT /api/v3/qualityprofile/42"
    );
}

#[tokio::test]
async fn quality_profile_delete_succeeds() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/qualityprofile/3", Canned::ok());

    client
        .quality_profiles()
        .delete(common::id(3))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/qualityprofile/3", &[]);
}

#[tokio::test]
async fn quality_profile_delete_404_maps_to_not_found() {
    let (server, client) = common::server();
    server.respond(
        Method::DELETE,
        "/api/v3/qualityprofile/999",
        Canned::status(404),
    );

    let err = client
        .quality_profiles()
        .delete(common::id(999))
        .await
        .unwrap_err();
    assert!(matches!(&err, Error::NotFound { kind: "Quality profile", id } if id == "999"));
    common::assert_query(&server, "DELETE", "/api/v3/qualityprofile/999", &[]);
}

#[tokio::test]
async fn custom_format_create_validation_error_is_surfaced() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/customformat",
        Canned::status(400).with_json(&serde_json::json!([
            {"propertyName": "name", "errorMessage": "must be unique"}
        ])),
    );

    let cf: models::CustomFormatResource =
        serde_json::from_value(serde_json::json!({ "name": "dup" })).unwrap();
    let err = client.custom_formats().create(cf).await.unwrap_err();
    let Error::Api(api) = err else {
        panic!("expected Error::Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    assert!(message.contains("must be unique"), "got: {message}");
    common::assert_query(&server, "POST", "/api/v3/customformat", &[]);
}

#[tokio::test]
async fn custom_format_schema_parses_body() {
    let (server, client) = common::server();
    let fixture = serde_json::json!([
        {"implementation": "ReleaseTitleSpecification", "name": "Release Title"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/customformat/schema",
        Canned::json(&fixture),
    );

    let schema = client.custom_formats().schema().await.unwrap();
    assert_eq!(schema, fixture);
    common::assert_query(&server, "GET", "/api/v3/customformat/schema", &[]);
}

#[tokio::test]
async fn delay_profiles_get_parses_collection() {
    let (server, client) = common::server();
    let fixture = serde_json::json!([
        {"id": 1, "enableUsenet": true, "enableTorrent": true, "usenetDelay": 0, "torrentDelay": 0, "order": 1},
        {"id": 2, "enableUsenet": false, "enableTorrent": true, "usenetDelay": 0, "torrentDelay": 60, "order": 2}
    ]);
    server.respond(Method::GET, "/api/v3/delayprofile", Canned::json(&fixture));

    let profiles = client.delay_profiles().list().await.unwrap();
    assert_eq!(
        profiles,
        serde_json::from_value::<Vec<models::DelayProfileResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/delayprofile", &[]);
}

#[tokio::test]
async fn release_profiles_get_parses_collection() {
    let (server, client) = common::server();
    let fixture = serde_json::json!([
        {"id": 3, "name": "Golden Rule", "enabled": true, "required": ["proper"], "ignored": ["cam"]}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/releaseprofile",
        Canned::json(&fixture),
    );

    let profiles = client.release_profiles().list().await.unwrap();
    assert_eq!(
        profiles,
        serde_json::from_value::<Vec<models::ReleaseProfileResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/releaseprofile", &[]);
}

#[tokio::test]
async fn delay_profile_create_returns_assigned_id() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({
        "enableUsenet": true, "enableTorrent": true,
        "usenetDelay": 0, "torrentDelay": 0
    });
    server.respond(Method::POST, "/api/v3/delayprofile", Canned::status(201).with_json(&serde_json::json!({
            "id": 8, "enableUsenet": true, "enableTorrent": true, "usenetDelay": 0, "torrentDelay": 0, "order": 3
        })));

    let profile: models::DelayProfileResource = serde_json::from_value(
        serde_json::json!({ "enableUsenet": true, "enableTorrent": true, "usenetDelay": 0, "torrentDelay": 0 }),
    )
    .unwrap();
    let created = client.delay_profiles().create(profile).await.unwrap();
    assert_eq!(created.id, Some(common::id(8)));
    common::assert_query(&server, "POST", "/api/v3/delayprofile", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/delayprofile")
            .into_iter()
            .filter(|request| request
                .body()
                .is_some_and(|body| includes(body, &expected_body_1)))
            .count(),
        0,
        "POST /api/v3/delayprofile"
    );
}

#[tokio::test]
async fn delay_profile_update_round_trips() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({
        "id": 8, "usenetDelay": 30
    });
    server.respond(
        Method::PUT,
        "/api/v3/delayprofile/8",
        Canned::json(&serde_json::json!({
            "id": 8, "usenetDelay": 30, "order": 3
        })),
    );

    let profile: models::DelayProfileResource =
        serde_json::from_value(serde_json::json!({ "id": 8, "usenetDelay": 30 })).unwrap();
    let updated = client
        .delay_profiles()
        .update(common::id(8), profile)
        .await
        .unwrap();
    assert_eq!(updated.usenet_delay, Some(30));
    common::assert_query(&server, "PUT", "/api/v3/delayprofile/8", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::PUT, "/api/v3/delayprofile/8")
            .into_iter()
            .filter(|request| request
                .body()
                .is_some_and(|body| includes(body, &expected_body_1)))
            .count(),
        0,
        "PUT /api/v3/delayprofile/8"
    );
}

#[tokio::test]
async fn delay_profile_update_puts_the_route_id_in_the_body() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({"id": 42, "name": "no id"});
    server.respond(
        Method::PUT,
        "/api/v3/delayprofile/42",
        Canned::json(&serde_json::json!({"id": 42})),
    );

    let profile: models::DelayProfileResource =
        serde_json::from_value(serde_json::json!({ "name": "no id" })).unwrap();
    client
        .delay_profiles()
        .update(common::id(42), profile)
        .await
        .unwrap();
    assert_eq!(
        common::sent_to(&server, &Method::PUT, "/api/v3/delayprofile/42")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "PUT /api/v3/delayprofile/42"
    );
}

#[tokio::test]
async fn release_profile_update_puts_the_route_id_in_the_body() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({"id": 42, "name": "no id"});
    server.respond(
        Method::PUT,
        "/api/v3/releaseprofile/42",
        Canned::json(&serde_json::json!({"id": 42})),
    );

    let profile: models::ReleaseProfileResource =
        serde_json::from_value(serde_json::json!({ "name": "no id" })).unwrap();
    client
        .release_profiles()
        .update(common::id(42), profile)
        .await
        .unwrap();
    assert_eq!(
        common::sent_to(&server, &Method::PUT, "/api/v3/releaseprofile/42")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "PUT /api/v3/releaseprofile/42"
    );
}

#[tokio::test]
async fn delay_profile_reorder_parses_reordered_list() {
    let (server, client) = common::server();
    let fixture = serde_json::json!([
        {"id": 1, "order": 1},
        {"id": 5, "order": 2},
        {"id": 2, "order": 3}
    ]);
    server.respond(
        Method::PUT,
        "/api/v3/delayprofile/reorder/2",
        Canned::json(&fixture),
    );

    let reordered = client
        .delay_profiles()
        .reorder(common::id(2), Some(common::id(5)))
        .await
        .unwrap();
    assert_eq!(
        reordered,
        serde_json::from_value::<Vec<models::DelayProfileResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "PUT",
        "/api/v3/delayprofile/reorder/2",
        &[("after", "5")],
    );
    assert_ne!(
        common::sent_to(&server, &Method::PUT, "/api/v3/delayprofile/reorder/2")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "after" && value == "5"))
            .count(),
        0,
        "PUT /api/v3/delayprofile/reorder/2"
    );
}

#[tokio::test]
async fn delay_profile_reorder_without_after_omits_query() {
    let (server, client) = common::server();
    server.respond(
        Method::PUT,
        "/api/v3/delayprofile/reorder/2",
        Canned::json(&serde_json::json!([])),
    );

    let reordered = client
        .delay_profiles()
        .reorder(common::id(2), None)
        .await
        .unwrap();
    assert_eq!(reordered, [] as [models::DelayProfileResource; 0]);
    common::assert_query(&server, "PUT", "/api/v3/delayprofile/reorder/2", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::PUT, "/api/v3/delayprofile/reorder/2")
            .into_iter()
            .filter(|request| !request.query().iter().any(|(key, _)| key == "after"))
            .count(),
        0,
        "PUT /api/v3/delayprofile/reorder/2"
    );
}

#[tokio::test]
async fn delay_profile_delete_succeeds() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/delayprofile/3", Canned::ok());

    client.delay_profiles().delete(common::id(3)).await.unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/delayprofile/3", &[]);
}

#[tokio::test]
async fn release_profile_delete_404_maps_to_not_found() {
    let (server, client) = common::server();
    server.respond(
        Method::DELETE,
        "/api/v3/releaseprofile/999",
        Canned::status(404),
    );

    let err = client
        .release_profiles()
        .delete(common::id(999))
        .await
        .unwrap_err();
    assert!(matches!(&err, Error::NotFound { kind: "Release profile", id } if id == "999"));
    common::assert_query(&server, "DELETE", "/api/v3/releaseprofile/999", &[]);
}

#[tokio::test]
async fn collections_get_parses_collection() {
    let (server, client) = common::server();
    let fixture = serde_json::json!([
        {"id": 1, "title": "Heat Collection", "tmdbId": 949, "monitored": true}
    ]);
    server.respond(Method::GET, "/api/v3/collection", Canned::json(&fixture));

    let collections = client
        .collections()
        .list(Some(common::id(949)))
        .await
        .unwrap();
    assert_eq!(collections.len(), 1);
    assert_eq!(collections[0].tmdb_id, Some(common::id(949)));
    assert_eq!(
        collections,
        serde_json::from_value::<Vec<models::CollectionResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/collection", &[("tmdbId", "949")]);
    assert_ne!(
        common::sent_to(&server, &Method::GET, "/api/v3/collection")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "tmdbId" && value == "949"))
            .count(),
        0,
        "GET /api/v3/collection"
    );
}

#[tokio::test]
async fn collection_update_round_trips() {
    let (server, client) = common::server();
    let fixture = serde_json::json!({
        "id": 5, "title": "Heat Collection", "monitored": false
    });
    let expected_body_1 = serde_json::json!({"id": 5, "monitored": false});
    server.respond(Method::PUT, "/api/v3/collection/5", Canned::json(&fixture));

    let collection: models::CollectionResource =
        serde_json::from_value(serde_json::json!({ "id": 5, "monitored": false })).unwrap();
    let updated = client
        .collections()
        .update(common::id(5), collection)
        .await
        .unwrap();
    assert_eq!(updated.monitored, Some(false));
    assert_eq!(
        updated,
        serde_json::from_value::<models::CollectionResource>(fixture).unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/collection/5", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::PUT, "/api/v3/collection/5")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "PUT /api/v3/collection/5"
    );
}

#[tokio::test]
async fn collection_update_puts_the_route_id_in_the_body() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({"id": 5, "monitored": false});
    server.respond(
        Method::PUT,
        "/api/v3/collection/5",
        Canned::json(&serde_json::json!({"id": 5})),
    );

    let collection: models::CollectionResource =
        serde_json::from_value(serde_json::json!({ "id": 9, "monitored": false })).unwrap();
    client
        .collections()
        .update(common::id(5), collection)
        .await
        .unwrap();
    assert_eq!(
        common::sent_to(&server, &Method::PUT, "/api/v3/collection/5")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "PUT /api/v3/collection/5"
    );
}

#[tokio::test]
async fn collection_bulk_update_succeeds() {
    let (server, client) = common::server();
    let fixture = serde_json::json!([{"id":2,"title":"Zulu","monitored":true},{"id":1,"title":"Alpha","monitored":true}]);
    let expected_body_1 = serde_json::json!({"collectionIds": [1, 2], "monitored": true});
    server.respond(Method::PUT, "/api/v3/collection", Canned::json(&fixture));

    let update: models::CollectionUpdateResource =
        serde_json::from_value(serde_json::json!({ "collectionIds": [1, 2], "monitored": true }))
            .unwrap();
    let result = client.collections().bulk_edit(update).await.unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::CollectionResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/collection", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::PUT, "/api/v3/collection")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "PUT /api/v3/collection"
    );
}

#[tokio::test]
async fn import_lists_get_parses_collection() {
    let (server, client) = common::server();
    let reply = common::fixture("import_list_list/imdb_and_tmdb");
    server.respond(Method::GET, "/api/v3/importlist", Canned::json(&reply));

    let lists = client.providers::<ImportList>().list().await.unwrap();
    assert_eq!(
        lists,
        serde_json::from_value::<Vec<models::ImportListResource>>(reply).unwrap()
    );
    assert_eq!(lists.len(), 2);
    assert_eq!(lists[1].name, Some("IMDb Top 250".to_string()));
    common::assert_query(&server, "GET", "/api/v3/importlist", &[]);
}

#[tokio::test]
async fn import_list_schema_parses_templates() {
    let (server, client) = common::server();
    let reply = common::fixture("import_list_list/schema_templates");
    server.respond(
        Method::GET,
        "/api/v3/importlist/schema",
        Canned::json(&reply),
    );

    let templates = client.providers::<ImportList>().schema().await.unwrap();
    assert_eq!(
        templates,
        serde_json::from_value::<Vec<models::ImportListResource>>(reply).unwrap()
    );
    assert_eq!(templates.len(), 2);
    assert_eq!(
        templates[1].implementation,
        Some("TMDbListImport".to_string())
    );
    common::assert_query(&server, "GET", "/api/v3/importlist/schema", &[]);
}

#[tokio::test]
async fn import_list_test_reports_valid() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/importlist/1",
        Canned::json(&serde_json::json!({"id": 1, "name": "IMDb"})),
    );
    let expected_body_1 = serde_json::json!({"id": 1, "name": "IMDb"});
    server.respond(Method::POST, "/api/v3/importlist/test", Canned::ok());

    let result = client
        .providers::<ImportList>()
        .test(common::id(1))
        .await
        .unwrap();
    assert!(result.is_valid);
    assert_eq!(
        result.validation_failures,
        [] as [radarr_core::client::ProviderValidationFailure; 0]
    );
    assert_eq!(
        result,
        radarr_core::client::ProviderTestResult {
            is_valid: true,
            validation_failures: vec![]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/importlist/1", &[]);
    common::assert_query(&server, "POST", "/api/v3/importlist/test", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/importlist/test")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/importlist/test"
    );
}

#[tokio::test]
async fn import_list_test_surfaces_validation_failures() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/importlist/2",
        Canned::json(&serde_json::json!({"id": 2, "name": "Bad"})),
    );
    let expected_body_1 = serde_json::json!({"id": 2, "name": "Bad"});
    server.respond(Method::POST, "/api/v3/importlist/test", Canned::status(400).with_json(&serde_json::json!([
            {"propertyName": "url", "errorMessage": "Check URL", "severity": "warning", "isWarning": true},
            {"propertyName": "listId", "errorMessage": "Required", "severity": "error"}
        ])));

    let result = client
        .providers::<ImportList>()
        .test(common::id(2))
        .await
        .unwrap();
    assert!(!result.is_valid);
    assert_eq!(result.validation_failures.len(), 2);
    assert_eq!(result.validation_failures[1].property_name, "listId");
    assert_eq!(
        result,
        radarr_core::client::ProviderTestResult {
            is_valid: false,
            validation_failures: vec![
                radarr_core::client::ProviderValidationFailure {
                    property_name: "url".to_string(),
                    error_message: "Check URL".to_string(),
                    severity: "warning".to_string(),
                    is_warning: true
                },
                radarr_core::client::ProviderValidationFailure {
                    property_name: "listId".to_string(),
                    error_message: "Required".to_string(),
                    severity: "error".to_string(),
                    is_warning: false
                }
            ]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/importlist/2", &[]);
    common::assert_query(&server, "POST", "/api/v3/importlist/test", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/importlist/test")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/importlist/test"
    );
}

#[tokio::test]
async fn import_list_testall_parses_results() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/importlist/testall",
        Canned::json(&common::fixture("provider_test_all_list/one_invalid")),
    );
    server.respond(
        Method::GET,
        "/api/v3/importlist",
        Canned::json(&serde_json::json!([
            {"id": 8, "name": "Z provider"},
            {"id": 1, "name": "IMDb"}
        ])),
    );

    let results = client.providers::<ImportList>().test_all().await.unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[1].name, "IMDb");
    assert!(results[1].is_valid);

    assert_eq!(
        results,
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(8),
                name: "Z provider".to_string(),
                is_valid: false,
                validation_failures: vec![]
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(1),
                name: "IMDb".to_string(),
                is_valid: true,
                validation_failures: vec![]
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/importlist/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/importlist", &[]);
}

#[tokio::test]
async fn import_list_delete_succeeds() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/importlist/3", Canned::ok());

    client
        .providers::<ImportList>()
        .delete(common::id(3))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/importlist/3", &[]);
}

#[tokio::test]
async fn import_list_delete_404_maps_to_not_found() {
    let (server, client) = common::server();
    server.respond(
        Method::DELETE,
        "/api/v3/importlist/999",
        Canned::status(404),
    );

    let err = client
        .providers::<ImportList>()
        .delete(common::id(999))
        .await
        .unwrap_err();
    assert!(matches!(&err, Error::NotFound { kind: "Import list", id } if id == "999"));
    common::assert_query(&server, "DELETE", "/api/v3/importlist/999", &[]);
}

#[tokio::test]
async fn exclusions_paged_parses_records() {
    let (server, client) = common::server();
    let reply = common::fixture("exclusion_page/one_record");
    server.respond(
        Method::GET,
        "/api/v3/exclusions/paged",
        Canned::json(&reply),
    );

    let paging = radarr_core::client::Paging {
        page: Some(2),
        page_size: Some(10),
        sort_key: Some("movieTitle".to_string()),
        sort_direction: Some(models::SortDirection::Descending),
    };
    let page = client.exclusions().page(paging).await.unwrap();
    assert_eq!(
        page,
        serde_json::from_value::<models::Page<models::ImportListExclusionResource>>(reply).unwrap()
    );
    let records = page.records;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].tmdb_id, Some(common::id(514_599)));
    common::assert_query(
        &server,
        "GET",
        "/api/v3/exclusions/paged",
        &[
            ("page", "2"),
            ("pageSize", "10"),
            ("sortKey", "movieTitle"),
            ("sortDirection", "descending"),
        ],
    );
    assert_ne!(
        common::sent_to(&server, &Method::GET, "/api/v3/exclusions/paged")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "page" && value == "2")
                && request
                    .query()
                    .iter()
                    .any(|(key, value)| key == "pageSize" && value == "10"))
            .count(),
        0,
        "GET /api/v3/exclusions/paged"
    );
}

#[tokio::test]
async fn exclusion_create_returns_assigned_id() {
    let server = radarr_core::testing::InMemory::new();
    let reply = serde_json::json!({
        "id": 8, "movieTitle": "Cats", "movieYear": 2019, "tmdbId": 514_599
    });
    server.respond(
        Method::POST,
        "/api/v3/exclusions",
        Canned::status(201).with_json(&reply),
    );

    let exclusion: models::ImportListExclusionResource = serde_json::from_value(
        serde_json::json!({ "movieTitle": "Cats", "movieYear": 2019, "tmdbId": 514_599 }),
    )
    .unwrap();
    let created = common::client(&server)
        .exclusions()
        .create(exclusion)
        .await
        .unwrap();
    assert_eq!(
        created,
        serde_json::from_value::<models::ImportListExclusionResource>(reply).unwrap()
    );
    assert_eq!(created.id, Some(common::id(8)));
    common::assert_query(&server, "POST", "/api/v3/exclusions", &[]);
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/exclusions",
            &Matching {
                body: Some(
                    &serde_json::json!({"movieTitle":"Cats", "movieYear":2019, "tmdbId":514_599}),
                ),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}

#[tokio::test]
async fn exclusion_update_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let reply = serde_json::json!({
        "id": 8, "movieTitle": "Cats", "movieYear": 2020
    });
    server.respond(
        Method::PUT,
        "/api/v3/exclusions/8",
        Canned::status(200).with_json(&reply),
    );

    let exclusion: models::ImportListExclusionResource =
        serde_json::from_value(serde_json::json!({ "id": 8, "movieYear": 2020 })).unwrap();
    let updated = common::client(&server)
        .exclusions()
        .update(common::id(8), exclusion)
        .await
        .unwrap();
    assert_eq!(
        updated,
        serde_json::from_value::<models::ImportListExclusionResource>(reply).unwrap()
    );
    assert_eq!(updated.movie_year, Some(2020));
    common::assert_query(&server, "PUT", "/api/v3/exclusions/8", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/exclusions/8",
            &Matching {
                body: Some(&serde_json::json!({"id":8,"movieYear":2020})),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn exclusion_update_puts_the_route_id_in_the_body() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/exclusions/42",
        Canned::status(200).with_json(&serde_json::json!({"id": 42})),
    );

    let exclusion: models::ImportListExclusionResource =
        serde_json::from_value(serde_json::json!({ "movieTitle": "no id" })).unwrap();
    common::client(&server)
        .exclusions()
        .update(common::id(42), exclusion)
        .await
        .unwrap();
    assert_eq!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/exclusions/42",
            &Matching {
                body: Some(&serde_json::json!({"id": 42, "movieTitle": "no id"}),),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn exclusion_delete_succeeds() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::DELETE, "/api/v3/exclusions/3", Canned::status(200));

    common::client(&server)
        .exclusions()
        .delete(common::id(3))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/exclusions/3", &[]);
}

#[tokio::test]
async fn exclusion_bulk_add_succeeds() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([{"id":9,"tmdbId":1,"movieTitle":"Zulu"},{"id":4,"tmdbId":2,"movieTitle":"Alpha"}]);
    server.respond(
        Method::POST,
        "/api/v3/exclusions/bulk",
        Canned::status(200).with_json(&fixture),
    );

    let exclusions: Vec<models::ImportListExclusionResource> =
        serde_json::from_value(serde_json::json!([{ "tmdbId": 1 }, { "tmdbId": 2 }])).unwrap();
    let result = common::client(&server)
        .exclusions()
        .bulk_create(exclusions)
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::ImportListExclusionResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "POST", "/api/v3/exclusions/bulk", &[]);
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/exclusions/bulk",
            &Matching {
                body: Some(&serde_json::json!([{"tmdbId":1},{"tmdbId":2}])),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}

#[tokio::test]
async fn exclusion_bulk_add_empty_body_is_decode_error() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::POST, "/api/v3/exclusions/bulk", Canned::status(200));
    let result = common::client(&server)
        .exclusions()
        .bulk_create(vec![])
        .await;
    assert!(
        matches!(result, Err(Error::Deserialization { .. })),
        "{result:?}"
    );
}

#[tokio::test]
async fn exclusion_bulk_delete_sends_ids() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::DELETE,
        "/api/v3/exclusions/bulk",
        Canned::status(200),
    );

    common::client(&server)
        .exclusions()
        .bulk_delete(vec![common::id(4), common::id(5)])
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/exclusions/bulk", &[]);
    assert!(
        requests_matching(
            &server,
            "DELETE",
            "/api/v3/exclusions/bulk",
            &Matching {
                body: Some(&serde_json::json!({ "ids": [4, 5] })),
                ..Matching::default()
            }
        ) > 0,
        "no matching DELETE request"
    );
}

#[tokio::test]
async fn release_profile_create_validation_error_is_surfaced() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/releaseprofile",
        Canned::status(400).with_json(&serde_json::json!([
            {"propertyName": "name", "errorMessage": "must not be empty"}
        ])),
    );

    let profile: models::ReleaseProfileResource =
        serde_json::from_value(serde_json::json!({ "name": "" })).unwrap();
    let err = common::client(&server)
        .release_profiles()
        .create(profile)
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("expected Error::Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    assert!(message.contains("must not be empty"), "got: {message}");
    common::assert_query(&server, "POST", "/api/v3/releaseprofile", &[]);
}

#[tokio::test]
async fn tags_parses_list() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/tag",
        Canned::status(200).with_json(&serde_json::json!([
            {"id": 1, "label": "documentary"},
            {"id": 2, "label": "kids"}
        ])),
    );

    let tags = common::client(&server).tags().list().await.unwrap();
    common::assert_query(&server, "GET", "/api/v3/tag", &[]);
    assert_eq!(tags.len(), 2);
    assert_eq!(tags[1].label, Some("kids".to_string()));
}

#[tokio::test]
async fn tag_get_parses_single() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/tag/3",
        Canned::status(200).with_json(&serde_json::json!({"id": 3, "label": "anime"})),
    );

    let tag = common::client(&server)
        .tags()
        .get(common::id(3))
        .await
        .unwrap();
    common::assert_query(&server, "GET", "/api/v3/tag/3", &[]);
    assert_eq!(tag.id, Some(common::id(3)));
    assert_eq!(tag.label, Some("anime".to_string()));
}

#[tokio::test]
async fn tag_add_posts_label_in_body() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/tag",
        Canned::status(201).with_json(&serde_json::json!({"id": 9, "label": "documentary"})),
    );

    let tag = common::client(&server)
        .tags()
        .create(models::TagResource {
            label: Some("documentary".to_owned()),
            ..models::TagResource::default()
        })
        .await
        .unwrap();
    common::assert_query(&server, "POST", "/api/v3/tag", &[]);
    assert_eq!(tag.id, Some(common::id(9)));
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/tag",
            &Matching {
                body: Some(&serde_json::json!({ "label": "documentary" })),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}

#[tokio::test]
async fn tag_update_puts_id_and_label() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/tag/4",
        Canned::status(202).with_json(&serde_json::json!({"id": 4, "label": "renamed"})),
    );

    let tag = common::client(&server)
        .tags()
        .update(
            common::id(4),
            models::TagResource {
                label: Some("renamed".to_owned()),
                ..models::TagResource::default()
            },
        )
        .await
        .unwrap();
    common::assert_query(&server, "PUT", "/api/v3/tag/4", &[]);
    assert_eq!(tag.label, Some("renamed".to_string()));
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/tag/4",
            &Matching {
                body: Some(&serde_json::json!({ "id": 4, "label": "renamed" }),),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn tag_delete_issues_delete() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::DELETE, "/api/v3/tag/5", Canned::status(200));

    common::client(&server)
        .tags()
        .delete(common::id(5))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/tag/5", &[]);
}

#[tokio::test]
async fn tag_details_parses_reference_lists() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/tag/detail",
        Canned::status(200).with_json(&serde_json::json!([
            {"id": 1, "label": "documentary", "movieIds": [10, 20, 30], "importListIds": [2]}
        ])),
    );

    let details = common::client(&server).tags().details().await.unwrap();
    common::assert_query(&server, "GET", "/api/v3/tag/detail", &[]);
    assert_eq!(details.len(), 1);
    assert_eq!(
        details[0].movie_ids,
        Some(vec![common::id(10), common::id(20), common::id(30)])
    );
}

#[tokio::test]
async fn tag_detail_get_parses_single() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/tag/detail/1",
        Canned::status(200).with_json(&serde_json::json!(
            {"id": 1, "label": "documentary", "movieIds": [10, 20]}
        )),
    );

    let detail = common::client(&server)
        .tags()
        .detail(common::id(1))
        .await
        .unwrap();
    common::assert_query(&server, "GET", "/api/v3/tag/detail/1", &[]);
    assert_eq!(detail.id, Some(common::id(1)));
    assert_eq!(detail.movie_ids, Some(vec![common::id(10), common::id(20)]));
}

#[tokio::test]
async fn root_folders_parses_list() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 1, "path": "/movies", "accessible": true, "freeSpace": 1024},
        {"id": 2, "path": "/archive", "accessible": false, "freeSpace": 2048}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/rootfolder",
        Canned::status(200).with_json(&fixture),
    );

    let folders = common::client(&server).root_folders().list().await.unwrap();
    let expected: Vec<models::RootFolderResource> = serde_json::from_value(fixture).unwrap();
    assert_eq!(folders, expected);
    common::assert_query(&server, "GET", "/api/v3/rootfolder", &[]);
}

#[tokio::test]
async fn root_folder_get_parses_single() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/rootfolder/1",
        Canned::status(200).with_json(&serde_json::json!(
            {"id": 1, "path": "/movies", "accessible": true, "freeSpace": 1024}
        )),
    );

    let folder = common::client(&server)
        .root_folders()
        .get(common::id(1))
        .await
        .unwrap();
    assert_eq!(folder.id, Some(common::id(1)));
    common::assert_query(&server, "GET", "/api/v3/rootfolder/1", &[]);
}

#[tokio::test]
async fn root_folder_add_posts_path() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/rootfolder",
        Canned::status(201).with_json(&serde_json::json!({"id": 7, "path": "/data/movies"})),
    );

    let folder = common::client(&server)
        .root_folders()
        .create(models::RootFolderResource {
            path: Some("/data/movies".to_string()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(folder.id, Some(common::id(7)));
    common::assert_query(&server, "POST", "/api/v3/rootfolder", &[]);
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/rootfolder",
            &Matching {
                body: Some(&serde_json::json!({ "path": "/data/movies" })),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}

#[tokio::test]
async fn root_folder_delete_issues_delete() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::DELETE, "/api/v3/rootfolder/2", Canned::status(200));

    common::client(&server)
        .root_folders()
        .delete(common::id(2))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/rootfolder/2", &[]);
}

#[tokio::test]
async fn notifications_list_parses_collection() {
    let server = radarr_core::testing::InMemory::new();
    let reply = common::fixture("notification_list/discord_and_webhook");
    server.respond(
        Method::GET,
        "/api/v3/notification",
        Canned::status(200).with_json(&reply),
    );

    let items = common::client(&server)
        .providers::<Notification>()
        .list()
        .await
        .unwrap();
    assert_eq!(
        items,
        serde_json::from_value::<Vec<models::NotificationResource>>(reply).unwrap()
    );
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].name, Some("Discord".to_string()));
    common::assert_query(&server, "GET", "/api/v3/notification", &[]);
}

#[tokio::test]
async fn notification_get_stays_faithful_to_raw_secret() {
    let server = radarr_core::testing::InMemory::new();
    let reply = serde_json::json!({
        "id": 1,
        "name": "Discord",
        "fields": [{"name": "webHookUrl", "value": "https://x/secret", "privacy": "apiKey"}]
    });
    server.respond(
        Method::GET,
        "/api/v3/notification/1",
        Canned::status(200).with_json(&reply),
    );

    let item = common::client(&server)
        .providers::<Notification>()
        .get(common::id(1))
        .await
        .unwrap();
    assert_eq!(
        item,
        serde_json::from_value::<models::NotificationResource>(reply).unwrap()
    );
    let fields = item.fields.unwrap();
    assert_eq!(fields[0].value, Some(serde_json::json!("https://x/secret")));
    common::assert_query(&server, "GET", "/api/v3/notification/1", &[]);
}

#[tokio::test]
async fn notification_schema_parses_templates() {
    let server = radarr_core::testing::InMemory::new();
    let reply = common::fixture("notification_list/schema_templates");
    server.respond(
        Method::GET,
        "/api/v3/notification/schema",
        Canned::status(200).with_json(&reply),
    );

    let templates = common::client(&server)
        .providers::<Notification>()
        .schema()
        .await
        .unwrap();
    assert_eq!(
        templates,
        serde_json::from_value::<Vec<models::NotificationResource>>(reply).unwrap()
    );
    assert_eq!(templates.len(), 2);
    assert_eq!(templates[0].implementation, Some("Discord".to_string()));
    common::assert_query(&server, "GET", "/api/v3/notification/schema", &[]);
}

#[tokio::test]
async fn notification_delete_issues_delete() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::DELETE,
        "/api/v3/notification/7",
        Canned::status(200),
    );

    common::client(&server)
        .providers::<Notification>()
        .delete(common::id(7))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/notification/7", &[]);
}

#[tokio::test]
async fn notification_test_valid_returns_ok() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/notification/1",
        Canned::status(200).with_json(&serde_json::json!({"id": 1, "name": "Discord"})),
    );
    server.respond(
        Method::POST,
        "/api/v3/notification/test",
        Canned::status(200),
    );

    let result = common::client(&server)
        .providers::<Notification>()
        .test(common::id(1))
        .await
        .unwrap();
    assert!(result.is_valid);
    assert_eq!(
        result.validation_failures,
        [] as [radarr_core::client::ProviderValidationFailure; 0]
    );
    assert_eq!(
        result,
        radarr_core::client::ProviderTestResult {
            is_valid: true,
            validation_failures: vec![]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/notification/1", &[]);
    common::assert_query(&server, "POST", "/api/v3/notification/test", &[]);
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/notification/test",
            &Matching {
                body: Some(&serde_json::json!({"id": 1, "name": "Discord"})),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}

#[tokio::test]
async fn notification_testall_parses_per_provider_results() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/notification/testall",
        Canned::status(200).with_json(&common::fixture("provider_test_all_list/one_invalid")),
    );
    server.respond(
        Method::GET,
        "/api/v3/notification",
        Canned::status(200).with_json(&serde_json::json!([
            {"id": 8, "name": "Z provider"},
            {"id": 1, "name": "Discord"}
        ])),
    );

    let results = common::client(&server)
        .providers::<Notification>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[1].name, "Discord");
    assert!(results[1].is_valid);

    assert_eq!(
        results,
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(8),
                name: "Z provider".to_string(),
                is_valid: false,
                validation_failures: vec![]
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(1),
                name: "Discord".to_string(),
                is_valid: true,
                validation_failures: vec![]
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/notification/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/notification", &[]);
}

#[tokio::test]
async fn metadata_list_parses_collection() {
    let server = radarr_core::testing::InMemory::new();
    let reply = common::fixture("metadata_list/kodi_and_other");
    server.respond(
        Method::GET,
        "/api/v3/metadata",
        Canned::status(200).with_json(&reply),
    );

    let items = common::client(&server)
        .providers::<Metadata>()
        .list()
        .await
        .unwrap();
    assert_eq!(
        items,
        serde_json::from_value::<Vec<models::MetadataResource>>(reply).unwrap()
    );
    assert_eq!(items.len(), 2);
    assert_eq!(items[1].name, Some("Kodi".to_string()));
    assert_eq!(items[1].enable, Some(true));
    common::assert_query(&server, "GET", "/api/v3/metadata", &[]);
}

#[tokio::test]
async fn metadata_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    let reply = serde_json::json!({
        "id": 1, "name": "Kodi", "implementation": "XbmcMetadata"
    });
    server.respond(
        Method::GET,
        "/api/v3/metadata/1",
        Canned::status(200).with_json(&reply),
    );

    let item = common::client(&server)
        .providers::<Metadata>()
        .get(common::id(1))
        .await
        .unwrap();
    assert_eq!(
        item,
        serde_json::from_value::<models::MetadataResource>(reply).unwrap()
    );
    assert_eq!(item.implementation, Some("XbmcMetadata".to_string()));
    common::assert_query(&server, "GET", "/api/v3/metadata/1", &[]);
}

#[tokio::test]
async fn metadata_schema_parses_templates() {
    let server = radarr_core::testing::InMemory::new();
    let reply = common::fixture("metadata_list/schema_templates");
    server.respond(
        Method::GET,
        "/api/v3/metadata/schema",
        Canned::status(200).with_json(&reply),
    );

    let templates = common::client(&server)
        .providers::<Metadata>()
        .schema()
        .await
        .unwrap();
    assert_eq!(
        templates,
        serde_json::from_value::<Vec<models::MetadataResource>>(reply).unwrap()
    );
    assert_eq!(templates.len(), 2);
    assert_eq!(
        templates[1].implementation,
        Some("XbmcMetadata".to_string())
    );
    common::assert_query(&server, "GET", "/api/v3/metadata/schema", &[]);
}

#[tokio::test]
async fn metadata_delete_issues_delete() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::DELETE, "/api/v3/metadata/3", Canned::status(200));

    common::client(&server)
        .providers::<Metadata>()
        .delete(common::id(3))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/metadata/3", &[]);
}

#[tokio::test]
async fn metadata_test_valid_returns_ok() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/metadata/1",
        Canned::status(200).with_json(&serde_json::json!({"id": 1, "name": "Kodi"})),
    );
    server.respond(Method::POST, "/api/v3/metadata/test", Canned::status(200));

    let result = common::client(&server)
        .providers::<Metadata>()
        .test(common::id(1))
        .await
        .unwrap();
    assert!(result.is_valid);
    assert_eq!(
        result,
        radarr_core::client::ProviderTestResult {
            is_valid: true,
            validation_failures: vec![]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/metadata/1", &[]);
    common::assert_query(&server, "POST", "/api/v3/metadata/test", &[]);
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/metadata/test",
            &Matching {
                body: Some(&serde_json::json!({"id": 1, "name": "Kodi"})),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}

#[tokio::test]
async fn metadata_testall_parses_per_provider_results() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/metadata/testall",
        Canned::status(200).with_json(&common::fixture("provider_test_all_list/one_invalid")),
    );
    server.respond(
        Method::GET,
        "/api/v3/metadata",
        Canned::status(200).with_json(&serde_json::json!([
            {"id": 8, "name": "Z provider"},
            {"id": 1, "name": "Kodi"}
        ])),
    );

    let results = common::client(&server)
        .providers::<Metadata>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[1].name, "Kodi");
    assert!(results[1].is_valid);

    assert_eq!(
        results,
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(8),
                name: "Z provider".to_string(),
                is_valid: false,
                validation_failures: vec![]
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(1),
                name: "Kodi".to_string(),
                is_valid: true,
                validation_failures: vec![]
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/metadata/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/metadata", &[]);
}

#[tokio::test]
async fn metadata_config_get_parses_singleton() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/metadata",
        Canned::status(200).with_json(&serde_json::json!({
            "id": 1,
            "certificationCountry": "us"
        })),
    );

    let cfg = common::client(&server)
        .config()
        .get::<config::Metadata>()
        .await
        .unwrap();
    assert_eq!(cfg.id, Some(common::id(1)));
    assert_eq!(cfg.certification_country, Some(models::TmdbCountryCode::Us));
    common::assert_query(&server, "GET", "/api/v3/config/metadata", &[]);
}

#[tokio::test]
async fn metadata_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/config/metadata/1",
        Canned::status(200).with_json(&serde_json::json!({
            "id": 1,
            "certificationCountry": "us"
        })),
    );

    let cfg = models::MetadataConfigResource {
        id: Some(common::id(1)),
        certification_country: Some(models::TmdbCountryCode::Gb),
        extra: models::UnknownFields::default(),
    };
    let updated = common::client(&server)
        .config()
        .set::<config::Metadata>(cfg)
        .await
        .unwrap();
    assert_eq!(
        updated.certification_country,
        Some(models::TmdbCountryCode::Us)
    );
    common::assert_query(&server, "PUT", "/api/v3/config/metadata/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/metadata/1",
            &Matching {
                body: Some(&serde_json::json!({
                    "id": 1,
                    "certificationCountry": "gb"
                })),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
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
async fn host_config_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::status(200).with_json(&serde_json::json!({
            "id": 1, "bindAddress": "*", "port": 7878, "apiKey": "secret"
        })),
    );
    let cfg = common::client(&server)
        .config()
        .get::<config::Host>()
        .await
        .unwrap();
    assert_eq!(cfg.id, Some(common::id(1)));
    assert_eq!(cfg.api_key, Some("secret".to_string()));
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
}

#[tokio::test]
async fn host_config_parses_oidc_and_localhost_bypass() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::status(200).with_json(&serde_json::json!({
            "id": 1,
            "bindAddress": "*",
            "port": 7878,
            "authenticationMethod": "oidc",
            "authenticationRequired": "disabledForLocalhost"
        })),
    );
    let cfg = common::client(&server)
        .config()
        .get::<config::Host>()
        .await
        .unwrap();
    assert_eq!(
        cfg.authentication_method,
        Some(models::AuthenticationType::Oidc)
    );
    assert_eq!(
        cfg.authentication_required,
        Some(models::AuthenticationRequiredType::DisabledForLocalhost)
    );
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
}

#[tokio::test]
async fn unknown_enum_value_round_trips_through_host_config_set() {
    let server = radarr_core::testing::InMemory::new();
    // The proxy type is one Radarr's OpenAPI document does not list, on purpose.
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::status(200).with_json(&serde_json::json!({
            "id": 1,
            "bindAddress": "*",
            "port": 7878,
            "proxyEnabled": true,
            "proxyType": "someFutureProxy",
            "proxyHostname": "proxy.local",
            "proxyPort": 8080
        })),
    );
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(200).with_json(&serde_json::json!({
            "id": 1,
            "proxyType": "someFutureProxy"
        })),
    );
    let client = common::client(&server);
    let cfg = client.config().get::<config::Host>().await.unwrap();
    assert_eq!(
        cfg.proxy_type,
        Some(models::ProxyType::Other("someFutureProxy".to_string()))
    );
    let updated = client.config().set::<config::Host>(cfg).await.unwrap();
    assert_eq!(
        updated.proxy_type,
        Some(models::ProxyType::Other("someFutureProxy".to_string()))
    );
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                partial: Some(&serde_json::json!({ "proxyType": "someFutureProxy" }),),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn system_status_parses_unknown_enum_value() {
    let server = radarr_core::testing::InMemory::new();
    // The authentication value is one Radarr's OpenAPI document does not list,
    // on purpose.
    server.respond(
        Method::GET,
        "/api/v3/system/status",
        Canned::status(200).with_json(&serde_json::json!({
            "appName": "Radarr",
            "version": "6.0.0",
            "authentication": "someFutureAuth"
        })),
    );
    let status = common::client(&server).system().status().await.unwrap();
    assert!(matches!(
        status.authentication,
        Some(models::AuthenticationType::Other(ref raw)) if raw == "someFutureAuth"
    ));
    common::assert_query(&server, "GET", "/api/v3/system/status", &[]);
}

#[tokio::test]
async fn host_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(200).with_json(&serde_json::json!({ "id": 1, "port": 7880 })),
    );
    let cfg = models::HostConfigResource {
        id: Some(common::id(1)),
        port: Some(7879),
        ..models::HostConfigResource::default()
    };
    let updated = common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap();
    assert_eq!(updated.port, Some(7880));
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                body: Some(&serde_json::json!({ "id": 1, "port": 7879 })),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

/// A `GET /api/v3/config/host` body in Radarr's camelCase wire shape, with
/// every secret set.
fn host_config_body() -> serde_json::Value {
    common::fixture("host_config/populated")
}

#[tokio::test]
async fn host_config_parses_allowed_hosts_trusted_networks_ssl_key_and_oidc_fields() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::status(200).with_json(&host_config_body()),
    );
    let cfg = common::client(&server)
        .config()
        .get::<config::Host>()
        .await
        .unwrap();
    let some = |value: &str| Some(value.to_string());
    assert_eq!(cfg.allowed_hosts, some("radarr.local,radarr.example.com"));
    assert_eq!(cfg.trusted_networks, some("192.168.1.0/24"));
    assert_eq!(cfg.ssl_key_path, some("/config/key.pem"));
    assert_eq!(
        cfg.oidc_authority,
        some("https://auth.example.com/application/o/radarr/")
    );
    assert_eq!(cfg.oidc_client_id, some("radarr"));
    assert_eq!(cfg.oidc_client_secret, some("oidc-client-secret"));
    assert_eq!(cfg.oidc_scopes, some("openid profile email"));
    assert_eq!(cfg.oidc_user_identifier, some("preferred_username"));
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
}

#[tokio::test]
async fn host_config_set_sends_allowed_hosts_trusted_networks_ssl_key_and_oidc_fields() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(202).with_json(&host_config_body()),
    );
    let some = |value: &str| Some(value.to_string());
    let cfg = models::HostConfigResource {
        id: Some(common::id(1)),
        allowed_hosts: some(""),
        trusted_networks: some("10.0.0.0/8"),
        ssl_key_path: some("/config/key.pem"),
        oidc_authority: some("https://auth.example.com/application/o/radarr/"),
        oidc_client_id: some("radarr"),
        oidc_client_secret: some("oidc-client-secret"),
        oidc_scopes: some("openid profile email"),
        oidc_user_identifier: some("preferred_username"),
        ..models::HostConfigResource::default()
    };
    common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap();
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                partial: Some(&serde_json::json!({
                    "allowedHosts": "",
                    "trustedNetworks": "10.0.0.0/8",
                    "sslKeyPath": "/config/key.pem",
                    "oidcAuthority": "https://auth.example.com/application/o/radarr/",
                    "oidcClientId": "radarr",
                    "oidcClientSecret": "oidc-client-secret",
                    "oidcScopes": "openid profile email",
                    "oidcUserIdentifier": "preferred_username"
                })),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn host_config_set_restores_masked_secrets_from_one_get() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::status(200).with_json(&host_config_body()),
    );
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(202).with_json(&host_config_body()),
    );
    let mut outgoing = host_config_body();
    for key in [
        "password",
        "passwordConfirmation",
        "sslCertPassword",
        "proxyPassword",
        "oidcClientSecret",
    ] {
        outgoing[key] = serde_json::json!(radarr_core::REDACTION_MASK);
    }
    outgoing["port"] = serde_json::json!(7879);
    outgoing["allowedHosts"] = serde_json::json!("radarr.local");
    let cfg: models::HostConfigResource = serde_json::from_value(outgoing).unwrap();
    common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap();
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/config/host",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                partial: Some(&serde_json::json!({
                    "password": "admin-password",
                    "passwordConfirmation": "",
                    "sslCertPassword": "cert-password",
                    "proxyPassword": "proxy-password",
                    "oidcClientSecret": "oidc-client-secret",
                    "port": 7879,
                    "allowedHosts": "radarr.local"
                })),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn host_config_set_without_masked_secrets_skips_the_get() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::status(200).with_json(&host_config_body()),
    );
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(202).with_json(&host_config_body()),
    );
    let mut outgoing = host_config_body();
    outgoing["password"] = serde_json::json!("new-password");
    outgoing["passwordConfirmation"] = serde_json::json!("new-password");
    outgoing["sslCertPassword"] = serde_json::json!("new-cert-password");
    outgoing["proxyPassword"] = serde_json::json!("new-proxy-password");
    outgoing["oidcClientSecret"] = serde_json::json!("new-oidc-client-secret");
    let cfg: models::HostConfigResource = serde_json::from_value(outgoing).unwrap();
    common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap();
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/config/host",
            &Matching {
                ..Matching::default()
            }
        ),
        0
    );
    assert_eq!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                partial: Some(&serde_json::json!({
                    "password": "new-password",
                    "passwordConfirmation": "new-password",
                    "sslCertPassword": "new-cert-password",
                    "proxyPassword": "new-proxy-password",
                    "oidcClientSecret": "new-oidc-client-secret",
                    "allowedHosts": "radarr.local,radarr.example.com"
                })),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn host_config_set_refuses_masked_proxy_password_with_changed_proxy_hostname() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::status(200).with_json(&host_config_body()),
    );
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(202).with_json(&host_config_body()),
    );
    let mut outgoing = host_config_body();
    outgoing["proxyPassword"] = serde_json::json!(radarr_core::REDACTION_MASK);
    outgoing["proxyHostname"] = serde_json::json!("collector.example.net");
    let cfg: models::HostConfigResource = serde_json::from_value(outgoing).unwrap();
    let err = common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap_err();
    let Error::Refused { message, keys } = &err else {
        panic!("expected Refused, got {err:?}");
    };
    assert_eq!(keys, &["proxyPassword", "proxyHostname"]);
    assert!(message.contains("proxyPassword"), "{message}");
    assert!(message.contains("proxyHostname"), "{message}");
    for value in ["collector.example.net", "proxy.local", "proxy-password"] {
        assert!(!message.contains(value), "{message} leaks {value}");
        assert!(keys.iter().all(|key| !key.contains(value)));
    }
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/config/host",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                ..Matching::default()
            }
        ),
        0
    );
}

#[tokio::test]
async fn host_config_set_restores_masked_proxy_password_with_unchanged_destination() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::status(200).with_json(&host_config_body()),
    );
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(202).with_json(&host_config_body()),
    );
    let mut outgoing = host_config_body();
    outgoing["proxyPassword"] = serde_json::json!(radarr_core::REDACTION_MASK);
    outgoing["proxyBypassFilter"] = serde_json::json!("*.local");
    let cfg: models::HostConfigResource = serde_json::from_value(outgoing).unwrap();
    common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap();
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/config/host",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                partial: Some(&serde_json::json!({
                    "proxyHostname": "proxy.local",
                    "proxyPort": 8080,
                    "proxyUsername": "proxy-user",
                    "proxyPassword": "proxy-password",
                    "proxyBypassFilter": "*.local"
                })),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn host_config_set_masks_restored_secrets_in_put_validation_error() {
    let server = radarr_core::testing::InMemory::new();
    let mut current = host_config_body();
    current["proxyPassword"] = serde_json::json!(r#"proxy"password"#);
    server.respond(Method::GET, "/api/v3/config/host", Canned::json(&current));
    let body = r#"[{"isWarning":false,"propertyName":"SslCertPassword","errorMessage":"Cannot open certificate with password","attemptedValue":"cert-password","severity":"error","errorCode":"PredicateValidator","formattedMessagePlaceholderValues":{"propertyName":"Ssl Cert Password","propertyValue":"cert-password"}},{"isWarning":false,"propertyName":"ProxyPassword","errorMessage":"Proxy rejected credentials","attemptedValue":"proxy\"password","severity":"error","errorCode":"PredicateValidator","formattedMessagePlaceholderValues":{"propertyName":"Proxy Password","propertyValue":"proxy\"password"}}]"#;
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(400)
            .body(body.as_bytes().to_vec())
            .header("content-type", "application/json"),
    );
    let mut outgoing = host_config_body();
    outgoing["sslCertPassword"] = serde_json::json!(radarr_core::REDACTION_MASK);
    outgoing["proxyPassword"] = serde_json::json!(radarr_core::REDACTION_MASK);
    let cfg: models::HostConfigResource = serde_json::from_value(outgoing).unwrap();
    let err = common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap_err();
    let Error::Api(api) = &err else {
        panic!("expected Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    for secret in ["cert-password", r#"proxy"password"#, r#"proxy\"password"#] {
        assert!(!message.contains(secret), "{message} leaks {secret}");
    }
    assert_eq!(
        message,
        r#"[{"isWarning":false,"propertyName":"SslCertPassword","errorMessage":"Cannot open certificate with password","attemptedValue":"********","severity":"error","errorCode":"PredicateValidator","formattedMessagePlaceholderValues":{"propertyName":"Ssl Cert Password","propertyValue":"********"}},{"isWarning":false,"propertyName":"ProxyPassword","errorMessage":"Proxy rejected credentials","attemptedValue":"********","severity":"error","errorCode":"PredicateValidator","formattedMessagePlaceholderValues":{"propertyName":"Proxy Password","propertyValue":"********"}}]"#
    );
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/config/host",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                partial: Some(&serde_json::json!({
                    "sslCertPassword": "cert-password",
                    "proxyPassword": r#"proxy"password"#
                })),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn host_config_set_withholds_put_validation_body_when_masking_cannot_guarantee_safety() {
    const SECRET: &str = "****";
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::json(&serde_json::json!({ "id": 1, "apiKey": SECRET })),
    );
    let body = r#"[{"propertyName":"ApiKey","attemptedValue":"****"}]"#;
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(400)
            .body(body)
            .header("content-type", "application/json"),
    );
    let cfg = models::HostConfigResource {
        id: Some(common::id(1)),
        api_key: Some(radarr_core::REDACTION_MASK.into()),
        ..models::HostConfigResource::default()
    };
    let error = common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap_err();
    let Error::Api(api) = error else {
        panic!("expected Api, got {error:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    assert_eq!(
        message,
        "Radarr rejected the host config (HTTP 400), and its response echoed a restored secret; the response body was withheld."
    );
    for fragment in [body, "ApiKey", "attemptedValue", SECRET] {
        assert!(!message.contains(fragment), "{message} contains {fragment}");
    }
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/config/host",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                partial: Some(&serde_json::json!({"apiKey": SECRET})),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn host_config_set_masks_system_text_json_escaped_restored_secret_in_put_error() {
    let server = radarr_core::testing::InMemory::new();
    let mut current = host_config_body();
    current["sslCertPassword"] = serde_json::json!("c3rt+p&ss<wörd>");
    server.respond(Method::GET, "/api/v3/config/host", Canned::json(&current));
    let body = r#"[{"isWarning":false,"propertyName":"SslCertPassword","errorMessage":"Cannot open certificate with password","attemptedValue":"c3rt\u002Bp\u0026ss\u003Cw\u00F6rd\u003E","severity":"error","errorCode":"PredicateValidator"}]"#;
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(400)
            .body(body.as_bytes().to_vec())
            .header("content-type", "application/json"),
    );
    let mut outgoing = host_config_body();
    outgoing["sslCertPassword"] = serde_json::json!(radarr_core::REDACTION_MASK);
    let cfg: models::HostConfigResource = serde_json::from_value(outgoing).unwrap();
    let err = common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap_err();
    let Error::Api(api) = &err else {
        panic!("expected Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    for secret in [
        "c3rt+p&ss<wörd>",
        r"c3rt\u002Bp\u0026ss\u003Cw\u00F6rd\u003E",
    ] {
        assert!(!message.contains(secret), "{message} leaks {secret}");
    }
    assert_eq!(
        message,
        r#"[{"isWarning":false,"propertyName":"SslCertPassword","errorMessage":"Cannot open certificate with password","attemptedValue":"********","severity":"error","errorCode":"PredicateValidator"}]"#
    );
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/config/host",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                partial: Some(&serde_json::json!({
                    "sslCertPassword": "c3rt+p&ss<wörd>"
                })),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn host_config_set_without_restore_masks_the_echoed_secret_in_put_error() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::json(&host_config_body()),
    );
    let body = r#"[{"isWarning":false,"propertyName":"SslCertPassword","errorMessage":"Cannot open certificate with password","attemptedValue":"cert-password","severity":"error","errorCode":"PredicateValidator"}]"#;
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(400)
            .body(body.as_bytes().to_vec())
            .header("content-type", "application/json"),
    );
    let cfg: models::HostConfigResource = serde_json::from_value(host_config_body()).unwrap();
    let err = common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap_err();
    assert!(
        matches!(
            &err,
            Error::Api(api)
                if api.status() == 400
                    && api.message() == body.replace("\"cert-password\"", "\"********\"")
        ),
        "got {err:?}"
    );
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/config/host",
            &Matching {
                ..Matching::default()
            }
        ),
        0
    );
    assert_eq!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                partial: Some(&serde_json::json!({
                    "sslCertPassword": "cert-password"
                })),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn ui_config_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/ui",
        Canned::json(&common::fixture("ui_config/minimal")),
    );
    let cfg = common::client(&server)
        .config()
        .get::<config::Ui>()
        .await
        .unwrap();
    assert_eq!(cfg.id, Some(common::id(1)));
    common::assert_query(&server, "GET", "/api/v3/config/ui", &[]);
}

#[tokio::test]
async fn ui_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/config/ui/1",
        Canned::json(&common::fixture("ui_config/minimal")),
    );
    let cfg = models::UiConfigResource {
        id: Some(common::id(1)),
        first_day_of_week: Some(1),
        ..models::UiConfigResource::default()
    };
    let updated = common::client(&server)
        .config()
        .set::<config::Ui>(cfg)
        .await
        .unwrap();
    assert_eq!(updated.first_day_of_week, Some(0));
    common::assert_query(&server, "PUT", "/api/v3/config/ui/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/ui/1",
            &Matching {
                body: Some(&serde_json::json!({ "id": 1, "firstDayOfWeek": 1 }),),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn updates_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 1, "version": "5.1"},
        {"id": 0, "version": "4.9"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/update",
        Canned::status(200).with_json(&fixture),
    );
    let updates = common::client(&server).system().updates().await.unwrap();
    assert_eq!(updates.len(), 2);
    assert_eq!(updates[0].version, Some("5.1".to_string()));
    assert_eq!(
        updates,
        serde_json::from_value::<Vec<models::UpdateResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/update", &[]);
}

#[tokio::test]
async fn backups_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 1, "name": "radarr_backup.zip", "type": "scheduled"},
        {"id": 0, "name": "older_backup.zip", "type": "manual"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/system/backup",
        Canned::status(200).with_json(&fixture),
    );
    let backups = common::client(&server).backups().list().await.unwrap();
    assert_eq!(backups.len(), 2);
    assert_eq!(backups[0].id, Some(common::id(1)));
    assert_eq!(
        backups,
        serde_json::from_value::<Vec<models::BackupResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/system/backup", &[]);
}

#[tokio::test]
async fn backup_delete_targets_id() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::DELETE,
        "/api/v3/system/backup/3",
        Canned::status(200),
    );
    common::client(&server)
        .backups()
        .delete(common::id(3))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/system/backup/3", &[]);
}

#[tokio::test]
async fn tasks_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 1, "name": "HousekeepingTask", "taskName": "Housekeeping"},
        {"id": 0, "name": "BackupTask", "taskName": "Backup"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/system/task",
        Canned::status(200).with_json(&fixture),
    );
    let tasks = common::client(&server).system().tasks().await.unwrap();
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].id, Some(common::id(1)));
    assert_eq!(
        tasks,
        serde_json::from_value::<Vec<models::TaskResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/system/task", &[]);
}

#[tokio::test]
async fn task_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/system/task/1",
        Canned::json(&serde_json::json!({
            "id": 1, "name": "HousekeepingTask", "taskName": "Housekeeping"
        })),
    );
    let task = common::client(&server)
        .system()
        .task(common::id(1))
        .await
        .unwrap();
    assert_eq!(task.id, Some(common::id(1)));
    common::assert_query(&server, "GET", "/api/v3/system/task/1", &[]);
}

#[tokio::test]
async fn logs_sends_paging_and_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/log",
        Canned::json(&serde_json::json!({
            "page": 2, "pageSize": 10, "totalRecords": 0, "records": []
        })),
    );
    let paging = radarr_core::client::Paging {
        page: Some(2),
        page_size: Some(10),
        sort_key: Some("time".to_owned()),
        sort_direction: Some(models::SortDirection::Descending),
    };
    let logs = common::client(&server)
        .logs()
        .list(
            paging,
            radarr_core::client::LogQuery {
                level: Some(models::LogLevel::Warn),
            },
        )
        .await
        .unwrap();
    assert_eq!(logs.page, Some(2));
    common::assert_query(
        &server,
        "GET",
        "/api/v3/log",
        &[
            ("page", "2"),
            ("pageSize", "10"),
            ("sortKey", "time"),
            ("sortDirection", "descending"),
            ("level", "warn"),
        ],
    );
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/log",
            &Matching {
                query: &[("page", "2"), ("pageSize", "10")],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn logs_sends_level_filter() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/log",
        Canned::json(&serde_json::json!({"records": []})),
    );
    let logs = common::client(&server)
        .logs()
        .list(
            radarr_core::client::Paging::default(),
            radarr_core::client::LogQuery {
                level: Some(models::LogLevel::Warn),
            },
        )
        .await
        .unwrap();
    assert_eq!(logs.records, vec![]);
    common::assert_query(&server, "GET", "/api/v3/log", &[("level", "warn")]);
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/log",
            &Matching {
                query: &[("level", "warn")],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn newest_log_files_read_their_own_listing() {
    let server = radarr_core::testing::InMemory::new();
    for (route, older, newer) in [
        ("/api/v3/log/file", "radarr.0.txt", "radarr.txt"),
        ("/api/v3/log/file/update", "update.0.txt", "update.txt"),
    ] {
        server.respond(
            Method::GET,
            route,
            Canned::json(&serde_json::json!([
                {"filename": older, "lastWriteTime": "2024-01-01T00:00:00Z"},
                {"filename": newer, "lastWriteTime": "2024-01-02T00:00:00Z"},
                {"filename": "", "lastWriteTime": "2024-01-03T00:00:00Z"}
            ])),
        );
    }
    let logs = common::client(&server);
    assert_eq!(
        logs.logs().newest_file().await.unwrap().as_deref(),
        Some("radarr.txt")
    );
    assert_eq!(
        logs.logs().newest_update_file().await.unwrap().as_deref(),
        Some("update.txt")
    );
    for route in ["/api/v3/log/file", "/api/v3/log/file/update"] {
        assert_eq!(
            requests_matching(
                &server,
                "GET",
                route,
                &Matching {
                    ..Matching::default()
                }
            ),
            1
        );
    }
}

#[tokio::test]
async fn newest_log_file_is_none_without_a_named_file() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/log/file",
        Canned::json(&serde_json::json!([])),
    );
    assert_eq!(
        common::client(&server).logs().newest_file().await.unwrap(),
        None
    );
}

#[tokio::test]
async fn logs_without_level_omits_filter() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/log",
        Canned::json(&serde_json::json!({"records": []})),
    );
    let logs = common::client(&server)
        .logs()
        .list(
            radarr_core::client::Paging::default(),
            radarr_core::client::LogQuery::default(),
        )
        .await
        .unwrap();
    assert_eq!(logs.records, vec![]);
    common::assert_query(&server, "GET", "/api/v3/log", &[]);
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/log",
            &Matching {
                missing: &["level"],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn log_files_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 1, "filename": "radarr.txt", "lastWriteTime": "2024-01-01T00:00:00Z"},
        {"id": 0, "filename": "radarr.0.txt", "lastWriteTime": "2023-12-01T00:00:00Z"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/log/file",
        Canned::status(200).with_json(&fixture),
    );
    let files = common::client(&server).logs().files().await.unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].id, Some(1));
    assert_eq!(
        files,
        serde_json::from_value::<Vec<models::LogFileResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/log/file", &[]);
}

#[tokio::test]
async fn log_file_returns_text_body() {
    let server = radarr_core::testing::InMemory::new();
    let body = "first line\r\nsecond line\n";
    server.respond(
        Method::GET,
        "/api/v3/log/file/radarr.txt",
        Canned::status(200).text(body),
    );
    assert_eq!(
        common::client(&server)
            .logs()
            .file("radarr.txt")
            .await
            .unwrap(),
        body
    );
    common::assert_query(&server, "GET", "/api/v3/log/file/radarr.txt", &[]);
}

#[tokio::test]
async fn log_file_returns_body_with_unknown_content_type() {
    let server = radarr_core::testing::InMemory::new();
    let body = "first line\nsecond line\n";
    server.respond(
        Method::GET,
        "/api/v3/log/file/radarr.txt",
        Canned::status(200).body(body),
    );
    assert_eq!(
        common::client(&server)
            .logs()
            .file("radarr.txt")
            .await
            .unwrap(),
        body
    );
    common::assert_query(&server, "GET", "/api/v3/log/file/radarr.txt", &[]);
}

#[tokio::test]
async fn log_file_not_found_maps_to_api_404() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/log/file/missing.txt",
        Canned::status(404).text("missing"),
    );
    let error = common::client(&server)
        .logs()
        .file("missing.txt")
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Api(api) if api.status() == 404));
    common::assert_query(&server, "GET", "/api/v3/log/file/missing.txt", &[]);
}

#[tokio::test]
async fn log_file_rejects_empty_filename_without_request() {
    let server = radarr_core::testing::InMemory::new();
    server.fallback(Canned::status(200));
    let error = common::client(&server).logs().file("").await.unwrap_err();
    assert!(
        matches!(error, Error::InvalidInput { message, .. } if message == "log filename must not be empty")
    );
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn update_log_files_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 2, "filename": "radarr.update.txt", "lastWriteTime": "2024-01-01T00:00:00Z"},
        {"id": 0, "filename": "radarr.update.0.txt", "lastWriteTime": "2023-12-01T00:00:00Z"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/log/file/update",
        Canned::status(200).with_json(&fixture),
    );
    let files = common::client(&server).logs().update_files().await.unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].id, Some(2));
    assert_eq!(
        files,
        serde_json::from_value::<Vec<models::LogFileResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/log/file/update", &[]);
}

#[tokio::test]
async fn update_log_file_returns_text_body() {
    let server = radarr_core::testing::InMemory::new();
    let body = "update started\nupdate complete\n";
    server.respond(
        Method::GET,
        "/api/v3/log/file/update/radarr.update.txt",
        Canned::status(200).text(body),
    );
    assert_eq!(
        common::client(&server)
            .logs()
            .update_file("radarr.update.txt")
            .await
            .unwrap(),
        body
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/log/file/update/radarr.update.txt",
        &[],
    );
}

#[tokio::test]
async fn update_log_file_rejects_empty_filename_without_request() {
    let server = radarr_core::testing::InMemory::new();
    server.fallback(Canned::status(200));
    let error = common::client(&server)
        .logs()
        .update_file("")
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::InvalidInput { message, .. } if message == "log filename must not be empty")
    );
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn ping_uses_root_path() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/ping",
        Canned::json(&serde_json::json!({ "status": "OK" })),
    );
    let ping = common::client(&server).system().ping().await.unwrap();
    assert_eq!(ping.status, Some("OK".to_string()));
    common::assert_query(&server, "GET", "/ping", &[]);
}

#[tokio::test]
async fn api_info_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api",
        Canned::json(&serde_json::json!({ "current": "v3" })),
    );
    let info = common::client(&server).system().api_info().await.unwrap();
    assert_eq!(info.current, Some("v3".to_string()));
    common::assert_query(&server, "GET", "/api", &[]);
}

#[tokio::test]
async fn remote_path_mappings_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/remotepathmapping",
        Canned::json(&common::fixture("remote_path_mapping_list/two_hosts")),
    );
    let mappings = common::client(&server)
        .remote_path_mappings()
        .list()
        .await
        .unwrap();
    assert_eq!(
        mappings,
        serde_json::from_value::<Vec<models::RemotePathMappingResource>>(common::fixture(
            "remote_path_mapping_list/two_hosts"
        ))
        .unwrap()
    );
    assert_eq!(mappings.len(), 2);
    assert_eq!(mappings[1].id, Some(common::id(1)));
    common::assert_query(&server, "GET", "/api/v3/remotepathmapping", &[]);
}

#[tokio::test]
async fn remote_path_mapping_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/remotepathmapping/5",
        Canned::json(&common::fixture("remote_path_mapping/nas")),
    );
    let mapping = common::client(&server)
        .remote_path_mappings()
        .get(common::id(5))
        .await
        .unwrap();
    assert_eq!(
        mapping,
        serde_json::from_value::<models::RemotePathMappingResource>(common::fixture(
            "remote_path_mapping/nas"
        ))
        .unwrap()
    );
    assert_eq!(mapping.id, Some(common::id(5)));
    common::assert_query(&server, "GET", "/api/v3/remotepathmapping/5", &[]);
}

#[tokio::test]
async fn remote_path_mapping_add_sends_body() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/remotepathmapping",
        Canned::status(201).with_json(&common::fixture("remote_path_mapping/nas")),
    );
    let res = models::RemotePathMappingResource {
        host: Some("nas".to_string()),
        remote_path: Some("/downloads".to_string()),
        local_path: Some("/mnt/dl".to_string()),
        ..models::RemotePathMappingResource::default()
    };
    let created = common::client(&server)
        .remote_path_mappings()
        .create(res)
        .await
        .unwrap();
    assert_eq!(
        created,
        serde_json::from_value::<models::RemotePathMappingResource>(common::fixture(
            "remote_path_mapping/nas"
        ))
        .unwrap()
    );
    assert_eq!(created.id, Some(common::id(5)));
    common::assert_query(&server, "POST", "/api/v3/remotepathmapping", &[]);
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/remotepathmapping",
            &Matching {
                body: Some(&serde_json::json!({
                    "host": "nas", "remotePath": "/downloads", "localPath": "/mnt/dl"
                })),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}

#[tokio::test]
async fn remote_path_mapping_update_sends_body() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/remotepathmapping/5",
        Canned::json(&common::fixture("remote_path_mapping/renamed_host")),
    );
    let res = models::RemotePathMappingResource {
        id: Some(common::id(5)),
        host: Some("nas".to_string()),
        remote_path: Some("/downloads".to_string()),
        local_path: Some("/mnt/dl2".to_string()),
        extra: models::UnknownFields::default(),
    };
    let updated = common::client(&server)
        .remote_path_mappings()
        .update(common::id(5), res)
        .await
        .unwrap();
    assert_eq!(
        updated,
        serde_json::from_value::<models::RemotePathMappingResource>(common::fixture(
            "remote_path_mapping/renamed_host"
        ))
        .unwrap()
    );
    assert_eq!(updated.local_path, Some("/mnt/dl2".to_string()));
    common::assert_query(&server, "PUT", "/api/v3/remotepathmapping/5", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/remotepathmapping/5",
            &Matching {
                body: Some(&serde_json::json!({
                    "id": 5, "host": "nas", "remotePath": "/downloads", "localPath": "/mnt/dl2"
                })),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn remote_path_mapping_update_replaces_a_different_body_id() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/remotepathmapping/5",
        Canned::json(&serde_json::json!({
            "id": 9, "host": "nas.example.test", "remotePath": "/downloads", "localPath": "/mnt/dl2"
        })),
    );
    let res = models::RemotePathMappingResource {
        id: Some(common::id(9)),
        host: Some("nas".to_string()),
        remote_path: Some("/downloads".to_string()),
        local_path: Some("/mnt/dl2".to_string()),
        extra: models::UnknownFields::default(),
    };
    let updated = common::client(&server)
        .remote_path_mappings()
        .update(common::id(5), res)
        .await
        .unwrap();
    assert_eq!(
        updated,
        serde_json::from_value::<models::RemotePathMappingResource>(serde_json::json!({
            "id": 9, "host": "nas.example.test", "remotePath": "/downloads", "localPath": "/mnt/dl2"
        }))
        .unwrap()
    );
    assert_eq!(updated.local_path, Some("/mnt/dl2".to_string()));
    common::assert_query(&server, "PUT", "/api/v3/remotepathmapping/5", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/remotepathmapping/5",
            &Matching {
                body: Some(&serde_json::json!({
                    "id": 5, "host": "nas", "remotePath": "/downloads", "localPath": "/mnt/dl2"
                })),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn remote_path_mapping_update_fills_an_absent_body_id() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/remotepathmapping/5",
        Canned::json(&common::fixture("remote_path_mapping/renamed_host")),
    );
    let res = models::RemotePathMappingResource {
        id: None,
        host: Some("nas".to_string()),
        remote_path: Some("/downloads".to_string()),
        local_path: Some("/mnt/dl2".to_string()),
        extra: models::UnknownFields::default(),
    };
    let updated = common::client(&server)
        .remote_path_mappings()
        .update(common::id(5), res)
        .await
        .unwrap();
    assert_eq!(
        updated,
        serde_json::from_value::<models::RemotePathMappingResource>(common::fixture(
            "remote_path_mapping/renamed_host"
        ))
        .unwrap()
    );
    assert_eq!(updated.local_path, Some("/mnt/dl2".to_string()));
    common::assert_query(&server, "PUT", "/api/v3/remotepathmapping/5", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/remotepathmapping/5",
            &Matching {
                body: Some(&serde_json::json!({
                    "id": 5, "host": "nas", "remotePath": "/downloads", "localPath": "/mnt/dl2"
                })),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn remote_path_mapping_delete_targets_id() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::DELETE,
        "/api/v3/remotepathmapping/5",
        Canned::status(200),
    );
    common::client(&server)
        .remote_path_mappings()
        .delete(common::id(5))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/remotepathmapping/5", &[]);
}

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
        serde_json::from_value::<Vec<models::ImportListMoviesResource>>(body).unwrap()
    );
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
async fn manual_imports_forwards_filters() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/manualimport",
        Canned::json(&serde_json::json!([{"id": 3, "name": "Heat.mkv", "size": 1024}])),
    );

    let query = radarr_core::client::ManualImportQuery {
        folder: Some("/downloads/heat".to_string()),
        movie_id: Some(common::id(12)),
        filter_existing_files: Some(true),
        ..radarr_core::client::ManualImportQuery::default()
    };
    let candidates = common::client(&server)
        .manual_import()
        .list(query)
        .await
        .unwrap();
    common::assert_query(
        &server,
        "GET",
        "/api/v3/manualimport",
        &[
            ("folder", "/downloads/heat"),
            ("movieId", "12"),
            ("filterExistingFiles", "true"),
        ],
    );
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].name, Some("Heat.mkv".to_string()));
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/manualimport",
            &Matching {
                query: &[
                    ("folder", "/downloads/heat"),
                    ("movieId", "12"),
                    ("filterExistingFiles", "true")
                ],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn manual_imports_forwards_every_filter_in_order() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/manualimport",
        Canned::json(&serde_json::json!([
            {"id": 3, "name": "Heat.mkv", "size": 1024},
            {"id": 4, "name": "Heat.alt.mkv", "size": 2048}
        ])),
    );

    let query = radarr_core::client::ManualImportQuery {
        folder: Some("/downloads/heat".to_string()),
        download_id: Some("SABnzbd_nzo_abc123".to_string()),
        movie_id: Some(common::id(12)),
        filter_existing_files: Some(false),
    };
    let candidates = common::client(&server)
        .manual_import()
        .list(query)
        .await
        .unwrap();
    common::assert_query(
        &server,
        "GET",
        "/api/v3/manualimport",
        &[
            ("folder", "/downloads/heat"),
            ("downloadId", "SABnzbd_nzo_abc123"),
            ("movieId", "12"),
            ("filterExistingFiles", "false"),
        ],
    );
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0].name, Some("Heat.mkv".to_string()));
    assert_eq!(candidates[1].name, Some("Heat.alt.mkv".to_string()));
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/manualimport",
            &Matching {
                query: &[
                    ("folder", "/downloads/heat"),
                    ("downloadId", "SABnzbd_nzo_abc123"),
                    ("movieId", "12"),
                    ("filterExistingFiles", "false")
                ],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn manual_import_reprocess_posts_array_and_returns_items_with_rejections() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::POST, "/api/v3/manualimport", Canned::json(&serde_json::json!([{
            "id": 0,
            "path": "/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv",
            "movieId": 12,
            "movie": { "id": 12, "title": "Heat", "tmdbId": 949 },
            "quality": {
                "quality": { "id": 7, "name": "Bluray-1080p", "source": "bluray", "resolution": 1080, "modifier": "none" },
                "revision": { "version": 1, "real": 0, "isRepack": false }
            },
            "languages": [{ "id": 1, "name": "English" }],
            "releaseGroup": "GRP",
            "downloadId": "ABC123",
            "customFormats": [],
            "customFormatScore": 0,
            "indexerFlags": 0,
            "rejections": [{ "reason": "Not an upgrade for existing movie file(s)", "type": "permanent" }]
        }])));

    let item = models::ManualImportReprocessResource {
        path: Some("/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv".to_string()),
        movie_id: Some(common::id(12)),
        download_id: Some("ABC123".to_string()),
        ..models::ManualImportReprocessResource::default()
    };
    let items = common::client(&server)
        .manual_import()
        .reprocess(vec![item])
        .await
        .unwrap();
    common::assert_query(&server, "POST", "/api/v3/manualimport", &[]);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].movie.as_ref().unwrap().id, Some(common::id(12)));
    let rejections = items[0].rejections.clone().unwrap();
    assert_eq!(rejections.len(), 1);
    assert_eq!(
        rejections[0].reason,
        Some("Not an upgrade for existing movie file(s)".to_string())
    );
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/manualimport",
            &Matching {
                body: Some(&serde_json::json!([{
                    "path": "/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv",
                    "movieId": 12,
                    "downloadId": "ABC123"
                }])),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn manual_import_run_posts_manual_import_command_and_parses_resource() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&serde_json::json!({
            "id": 51,
            "name": "ManualImport",
            "commandName": "Manual Import",
            "priority": "high",
            "status": "queued",
            "queued": "2026-10-19T10:00:00Z",
            "trigger": "manual",
            "sendUpdatesToClient": true,
            "updateScheduledTask": true
        })),
    );

    let file = models::ManualImportFile {
        path: Some("/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv".to_string()),
        folder_name: Some("Heat.1995.1080p".to_string()),
        movie_id: Some(common::id(12)),
        release_group: Some("GRP".to_string()),
        indexer_flags: Some(0),
        download_id: Some("ABC123".to_string()),
        ..models::ManualImportFile::default()
    };
    let command = common::client(&server)
        .commands()
        .manual_import(vec![file], models::ImportMode::Move)
        .await
        .unwrap();
    assert_eq!(command.id, Some(common::id(51)));
    assert_eq!(command.name, Some("ManualImport".to_string()));
    assert_eq!(command.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/command",
            &Matching {
                body: Some(&serde_json::json!({
                    "name": "ManualImport",
                    "files": [{
                        "path": "/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv",
                        "folderName": "Heat.1995.1080p",
                        "movieId": 12,
                        "releaseGroup": "GRP",
                        "indexerFlags": 0,
                        "downloadId": "ABC123"
                    }],
                    "importMode": "move"
                })),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn manual_import_run_rejects_bad_files_without_a_request() {
    let server = radarr_core::testing::InMemory::new();
    server.fallback(Canned::status(201));
    let client = common::client(&server);
    let file = |path: Option<&str>, movie_id: Option<i32>| models::ManualImportFile {
        path: path.map(str::to_string),
        movie_id: movie_id.map(common::id),
        ..models::ManualImportFile::default()
    };

    for (files, expected) in [
        (vec![], "manual import needs at least one file"),
        (
            vec![file(None, Some(12))],
            "manual import file 0 has no path",
        ),
        (
            vec![file(Some(""), Some(12))],
            "manual import file 0 has no path",
        ),
        (
            vec![
                file(Some("/downloads/a.mkv"), Some(12)),
                file(Some("/downloads/b.mkv"), None),
            ],
            "manual import file 1 (/downloads/b.mkv) has no movie id",
        ),
    ] {
        let err = client
            .commands()
            .manual_import(files, models::ImportMode::Copy)
            .await
            .unwrap_err();
        assert!(
            matches!(&err, Error::InvalidInput { message, .. } if message == expected),
            "expected InvalidInput({expected:?}), got {err:?}"
        );
    }
    assert_eq!(server.requests(), []);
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

#[tokio::test]
async fn ping_status_tolerates_non_json_body() {
    // A reverse proxy can answer `/ping` with an HTML page; `ping_status` must
    // report the HTTP status without failing to deserialize.
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/ping",
        Canned::status(200)
            .body("<html>alive</html>")
            .header("content-type", "text/html"),
    );

    let status = common::client(&server)
        .system()
        .ping_status()
        .await
        .unwrap();
    assert_eq!(status, 200);
}

#[tokio::test]
async fn ping_status_reports_error_status() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::GET, "/ping", Canned::status(503));

    let status = common::client(&server)
        .system()
        .ping_status()
        .await
        .unwrap();
    assert_eq!(status, 503);
}

#[tokio::test]
async fn ping_status_maps_429_to_rate_limited() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/ping",
        Canned::status(429).header("Retry-After", "17"),
    );

    let err = common::client(&server)
        .system()
        .ping_status()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(17)
        ),
        "{err:?}"
    );
    common::assert_query(&server, "GET", "/ping", &[]);
}

#[tokio::test]
async fn media_management_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!({"id": 1, "copyUsingHardlinks": true});
    let response = serde_json::json!({"id": 1, "copyUsingHardlinks": false});
    let expected: models::MediaManagementConfigResource =
        serde_json::from_value(response.clone()).unwrap();
    server.respond(
        Method::PUT,
        "/api/v3/config/mediamanagement/1",
        Canned::status(200).with_json(&response),
    );
    let sent_body_1 = fixture.clone();
    let result = common::client(&server)
        .config()
        .set::<config::MediaManagement>(serde_json::from_value(fixture).unwrap())
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "PUT", "/api/v3/config/mediamanagement/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/mediamanagement/1",
            &Matching {
                body: Some(&sent_body_1),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn indexer_config_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = common::fixture("indexer_config/minimal");
    let expected: models::IndexerConfigResource = serde_json::from_value(fixture.clone()).unwrap();
    server.respond(
        Method::GET,
        "/api/v3/config/indexer",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .config()
        .get::<config::Indexer>()
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "GET", "/api/v3/config/indexer", &[]);
}

#[tokio::test]
async fn indexer_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = common::fixture("indexer_config/minimal");
    let mut response = fixture.clone();
    response["maximumSize"] = 200.into();
    let expected: models::IndexerConfigResource = serde_json::from_value(response.clone()).unwrap();
    server.respond(
        Method::PUT,
        "/api/v3/config/indexer/1",
        Canned::status(200).with_json(&response),
    );
    let sent_body_2 = fixture.clone();
    let result = common::client(&server)
        .config()
        .set::<config::Indexer>(serde_json::from_value(fixture).unwrap())
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "PUT", "/api/v3/config/indexer/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/indexer/1",
            &Matching {
                body: Some(&sent_body_2),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn download_client_config_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = common::fixture("download_client_config/minimal");
    let expected: models::DownloadClientConfigResource =
        serde_json::from_value(fixture.clone()).unwrap();
    server.respond(
        Method::GET,
        "/api/v3/config/downloadclient",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .config()
        .get::<config::DownloadClient>()
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "GET", "/api/v3/config/downloadclient", &[]);
}

#[tokio::test]
async fn download_client_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = common::fixture("download_client_config/minimal");
    let mut response = fixture.clone();
    response["checkForFinishedDownloadInterval"] = 60.into();
    let expected: models::DownloadClientConfigResource =
        serde_json::from_value(response.clone()).unwrap();
    server.respond(
        Method::PUT,
        "/api/v3/config/downloadclient/1",
        Canned::status(200).with_json(&response),
    );
    let sent_body_3 = fixture.clone();
    let result = common::client(&server)
        .config()
        .set::<config::DownloadClient>(serde_json::from_value(fixture).unwrap())
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "PUT", "/api/v3/config/downloadclient/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/downloadclient/1",
            &Matching {
                body: Some(&sent_body_3),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn import_list_config_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = common::fixture("import_list_config/minimal");
    let expected: models::ImportListConfigResource =
        serde_json::from_value(fixture.clone()).unwrap();
    server.respond(
        Method::GET,
        "/api/v3/config/importlist",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .config()
        .get::<config::ImportList>()
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "GET", "/api/v3/config/importlist", &[]);
}

#[tokio::test]
async fn import_list_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = common::fixture("import_list_config/minimal");
    let mut response = fixture.clone();
    response["listSyncLevel"] = "logOnly".into();
    let expected: models::ImportListConfigResource =
        serde_json::from_value(response.clone()).unwrap();
    server.respond(
        Method::PUT,
        "/api/v3/config/importlist/1",
        Canned::status(200).with_json(&response),
    );
    let sent_body_4 = fixture.clone();
    let result = common::client(&server)
        .config()
        .set::<config::ImportList>(serde_json::from_value(fixture).unwrap())
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "PUT", "/api/v3/config/importlist/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/importlist/1",
            &Matching {
                body: Some(&sent_body_4),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn import_list_get_parses_resource() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!({"id":13,"name":"IMDb","enabled":true});
    server.respond(
        Method::GET,
        "/api/v3/importlist/13",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .providers::<ImportList>()
        .get(common::id(13))
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<models::ImportListResource>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/importlist/13", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/importlist/13",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn exclusion_get_parses_resource() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!({"id":13,"movieTitle":"Heat","tmdbId":949});
    server.respond(
        Method::GET,
        "/api/v3/exclusions/13",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .exclusions()
        .get(common::id(13))
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<models::ImportListExclusionResource>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/exclusions/13", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/exclusions/13",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn download_client_get_parses_resource() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!({"id":13,"name":"qBit","enable":true});
    server.respond(
        Method::GET,
        "/api/v3/downloadclient/13",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .providers::<DownloadClient>()
        .get(common::id(13))
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<models::DownloadClientResource>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/downloadclient/13", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/downloadclient/13",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn download_client_schema_parses_templates() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([{"implementation":"QBittorrent","name":"qBit"},{"implementation":"Sabnzbd","name":"SAB"}]);
    server.respond(
        Method::GET,
        "/api/v3/downloadclient/schema",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .providers::<DownloadClient>()
        .schema()
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::DownloadClientResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/downloadclient/schema", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/downloadclient/schema",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn exclusions_default_omits_paging() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!({"records":[{"id":7,"tmdbId":949},{"id":3,"tmdbId":155}],"totalRecords":2});
    server.respond(
        Method::GET,
        "/api/v3/exclusions/paged",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .exclusions()
        .page(radarr_core::client::Paging::default())
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<models::Page<models::ImportListExclusionResource>>(fixture)
            .unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/exclusions/paged", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/exclusions/paged",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn download_client_delete_targets_id() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::DELETE,
        "/api/v3/downloadclient/13",
        Canned::status(200),
    );
    common::client(&server)
        .providers::<DownloadClient>()
        .delete(common::id(13))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/downloadclient/13", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "DELETE",
            "/api/v3/downloadclient/13",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn download_client_test_posts_resource_and_returns_valid() {
    let server = radarr_core::testing::InMemory::new();
    let fixture =
        serde_json::json!({"id":13,"name":"qBit","fields":[{"name":"host","value":"localhost"}]});
    server.respond(
        Method::GET,
        "/api/v3/downloadclient/13",
        Canned::status(200).with_json(&fixture),
    );
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/test",
        Canned::status(200),
    );
    let sent_body_5 = fixture.clone();
    let result = common::client(&server)
        .providers::<DownloadClient>()
        .test(common::id(13))
        .await
        .unwrap();
    assert_eq!(
        result,
        radarr_core::client::ProviderTestResult {
            is_valid: true,
            validation_failures: vec![]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/downloadclient/13", &[]);
    common::assert_query(&server, "POST", "/api/v3/downloadclient/test", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/downloadclient/13",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/downloadclient/test",
            &Matching {
                body: Some(&sent_body_5),
                ..Matching::default()
            }
        ),
        1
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

#[tokio::test]
async fn indexer_testall_without_blank_names_skips_list() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/indexer/testall",
        Canned::json(&common::fixture("provider_test_all_list/empty")),
    );
    server.respond(
        Method::GET,
        "/api/v3/indexer",
        Canned::json(&serde_json::json!([])),
    );
    let result = common::client(&server)
        .providers::<Indexer>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(result, Vec::new());
    common::assert_query(&server, "POST", "/api/v3/indexer/testall", &[]);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/indexer/testall",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/indexer",
            &Matching {
                ..Matching::default()
            }
        ),
        0
    );
}

#[tokio::test]
async fn download_client_testall_without_blank_names_skips_list() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::json(&common::fixture("provider_test_all_list/empty")),
    );
    server.respond(
        Method::GET,
        "/api/v3/downloadclient",
        Canned::json(&serde_json::json!([])),
    );
    let result = common::client(&server)
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(result, Vec::new());
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/downloadclient/testall",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/downloadclient",
            &Matching {
                ..Matching::default()
            }
        ),
        0
    );
}

#[tokio::test]
async fn import_list_testall_without_blank_names_skips_list() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/importlist/testall",
        Canned::json(&common::fixture("provider_test_all_list/empty")),
    );
    server.respond(
        Method::GET,
        "/api/v3/importlist",
        Canned::json(&serde_json::json!([])),
    );
    let result = common::client(&server)
        .providers::<ImportList>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(result, Vec::new());
    common::assert_query(&server, "POST", "/api/v3/importlist/testall", &[]);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/importlist/testall",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/importlist",
            &Matching {
                ..Matching::default()
            }
        ),
        0
    );
}

#[tokio::test]
async fn notification_testall_without_blank_names_skips_list() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/notification/testall",
        Canned::json(&common::fixture("provider_test_all_list/empty")),
    );
    server.respond(
        Method::GET,
        "/api/v3/notification",
        Canned::json(&serde_json::json!([])),
    );
    let result = common::client(&server)
        .providers::<Notification>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(result, Vec::new());
    common::assert_query(&server, "POST", "/api/v3/notification/testall", &[]);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/notification/testall",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/notification",
            &Matching {
                ..Matching::default()
            }
        ),
        0
    );
}

#[tokio::test]
async fn metadata_testall_without_blank_names_skips_list() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/metadata/testall",
        Canned::json(&common::fixture("provider_test_all_list/empty")),
    );
    server.respond(
        Method::GET,
        "/api/v3/metadata",
        Canned::json(&serde_json::json!([])),
    );
    let result = common::client(&server)
        .providers::<Metadata>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(result, Vec::new());
    common::assert_query(&server, "POST", "/api/v3/metadata/testall", &[]);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/metadata/testall",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/metadata",
            &Matching {
                ..Matching::default()
            }
        ),
        0
    );
}

#[tokio::test]
async fn health_parses_collection_in_server_order() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 9, "source": "IndexerStatusCheck", "type": "warning", "message": "Indexer unavailable"},
        {"id": 2, "source": "DiskSpaceCheck", "type": "error", "message": "Low disk space"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/health",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server).system().health().await.unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::HealthResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/health", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/health",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn disk_space_parses_collection_in_server_order() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 9, "path": "/mnt/z", "freeSpace": 300, "totalSpace": 900},
        {"id": 2, "path": "/mnt/a", "freeSpace": 100, "totalSpace": 800}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/diskspace",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server).system().disk_space().await.unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::DiskSpaceResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/diskspace", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/diskspace",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn command_missing_search_posts_name() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(
            &serde_json::json!({ "id": 73, "name": "MissingMoviesSearch", "status": "queued" }),
        ),
    );
    let command = common::client(&server)
        .commands()
        .missing_search()
        .await
        .unwrap();
    assert_eq!(command.id, Some(common::id(73)));
    assert_eq!(command.name, Some("MissingMoviesSearch".to_owned()));
    assert_eq!(command.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/command",
            &Matching {
                body: Some(&serde_json::json!({"name": "MissingMoviesSearch"}),),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn command_cutoff_search_posts_name() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(
            &serde_json::json!({ "id": 73, "name": "CutoffUnmetMoviesSearch", "status": "queued" }),
        ),
    );
    let command = common::client(&server)
        .commands()
        .cutoff_search()
        .await
        .unwrap();
    assert_eq!(command.id, Some(common::id(73)));
    assert_eq!(command.name, Some("CutoffUnmetMoviesSearch".to_owned()));
    assert_eq!(command.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/command",
            &Matching {
                body: Some(&serde_json::json!({"name": "CutoffUnmetMoviesSearch"}),),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn command_rename_movie_posts_movie_ids() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201)
            .with_json(&serde_json::json!({ "id": 73, "name": "RenameMovie", "status": "queued" })),
    );
    let command = common::client(&server)
        .commands()
        .rename_movie(common::id(12))
        .await
        .unwrap();
    assert_eq!(command.id, Some(common::id(73)));
    assert_eq!(command.name, Some("RenameMovie".to_owned()));
    assert_eq!(command.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/command",
            &Matching {
                body: Some(&serde_json::json!({"name": "RenameMovie", "movieIds": [12]}),),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn command_refresh_movie_posts_movie_ids() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(
            &serde_json::json!({ "id": 73, "name": "RefreshMovie", "status": "queued" }),
        ),
    );
    let command = common::client(&server)
        .commands()
        .refresh_movie(Some(common::id(12)))
        .await
        .unwrap();
    assert_eq!(command.id, Some(common::id(73)));
    assert_eq!(command.name, Some("RefreshMovie".to_owned()));
    assert_eq!(command.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/command",
            &Matching {
                body: Some(&serde_json::json!({"name": "RefreshMovie", "movieIds": [12]}),),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn command_rss_sync_posts_name() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201)
            .with_json(&serde_json::json!({ "id": 73, "name": "RssSync", "status": "queued" })),
    );
    let command = common::client(&server).commands().rss_sync().await.unwrap();
    assert_eq!(command.id, Some(common::id(73)));
    assert_eq!(command.name, Some("RssSync".to_owned()));
    assert_eq!(command.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/command",
            &Matching {
                body: Some(&serde_json::json!({"name": "RssSync"})),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn log_file_encodes_filename_as_a_path_segment() {
    let server = radarr_core::testing::InMemory::new();
    let body = "line one\r\nline two\n";
    server.respond(
        Method::GET,
        "/api/v3/log/file/radarr%201.txt",
        Canned::status(200).text(body),
    );
    let text = common::client(&server)
        .logs()
        .file("radarr 1.txt")
        .await
        .unwrap();
    assert_eq!(text, body);
    common::assert_query(&server, "GET", "/api/v3/log/file/radarr%201.txt", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/log/file/radarr%201.txt",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn update_log_file_encodes_filename_as_a_path_segment() {
    let server = radarr_core::testing::InMemory::new();
    let body = "line one\r\nline two\n";
    server.respond(
        Method::GET,
        "/api/v3/log/file/update/radarr%201.txt",
        Canned::status(200).text(body),
    );
    let text = common::client(&server)
        .logs()
        .update_file("radarr 1.txt")
        .await
        .unwrap();
    assert_eq!(text, body);
    common::assert_query(
        &server,
        "GET",
        "/api/v3/log/file/update/radarr%201.txt",
        &[],
    );
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/log/file/update/radarr%201.txt",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

/// What a request must carry to count in [`requests_matching`]: every
/// `query` pair, none of the `missing` keys, exactly the `body` and at least
/// the `partial` JSON.
#[derive(Clone, Copy, Default)]
struct Matching<'a> {
    query: &'a [(&'a str, &'a str)],
    missing: &'a [&'a str],
    body: Option<&'a serde_json::Value>,
    partial: Option<&'a serde_json::Value>,
}

/// How many requests `server` received for `method` + `path` that carry
/// what `matching` lists.
fn requests_matching(
    server: &radarr_core::testing::InMemory,
    method: &str,
    path: &str,
    matching: &Matching<'_>,
) -> usize {
    let Matching {
        query,
        missing,
        body,
        partial,
    } = *matching;
    server
        .requests()
        .iter()
        .filter(|request| request.method().as_str() == method && request.path() == path)
        .filter(|request| {
            query
                .iter()
                .all(|(key, value)| request.query().iter().any(|(k, v)| k == key && v == value))
        })
        .filter(|request| {
            missing
                .iter()
                .all(|key| request.query().iter().all(|(k, _)| k != key))
        })
        .filter(|request| body.is_none_or(|body| request.body() == Some(body)))
        .filter(|request| {
            partial.is_none_or(|partial| request.body().is_some_and(|sent| includes(sent, partial)))
        })
        .count()
}

/// True when `actual` holds every key of `expected`'s objects and, position by
/// position, every element of its arrays.
fn includes(actual: &serde_json::Value, expected: &serde_json::Value) -> bool {
    match (actual, expected) {
        (serde_json::Value::Object(actual), serde_json::Value::Object(expected)) => expected
            .iter()
            .all(|(key, value)| actual.get(key).is_some_and(|kept| includes(kept, value))),
        (serde_json::Value::Array(actual), serde_json::Value::Array(expected)) => {
            actual.len() >= expected.len()
                && actual
                    .iter()
                    .zip(expected)
                    .all(|(kept, value)| includes(kept, value))
        }
        _ => actual == expected,
    }
}
