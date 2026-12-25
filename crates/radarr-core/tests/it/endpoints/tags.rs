use super::{Matching, requests_matching};
use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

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
    let import_lists: Option<Vec<models::ImportListId>> = Some(vec![common::id(2)]);
    assert_eq!(details[0].import_list_ids, import_lists);
}

#[test]
fn tag_details_write_back_every_id_radarr_sent() {
    let fixture = common::fixture("tag_details/sci_fi");
    let details: models::TagDetailsResource = serde_json::from_value(fixture.clone()).unwrap();
    assert_eq!(serde_json::to_value(details).unwrap(), fixture);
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
