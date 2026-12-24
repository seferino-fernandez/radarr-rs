use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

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
