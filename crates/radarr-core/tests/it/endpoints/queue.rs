use crate::common;

use radarr_core::client::QueueRemoval;
use radarr_core::testing::Canned;
use radarr_core::{Method, models};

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
