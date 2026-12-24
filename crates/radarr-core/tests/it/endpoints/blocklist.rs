use crate::common;

use radarr_core::client::BlocklistQuery;
use radarr_core::testing::Canned;
use radarr_core::{Method, models};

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
