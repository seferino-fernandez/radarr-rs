use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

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
