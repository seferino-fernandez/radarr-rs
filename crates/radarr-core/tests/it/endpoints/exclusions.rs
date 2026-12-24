use super::{Matching, requests_matching};
use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Error, Method, models};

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
