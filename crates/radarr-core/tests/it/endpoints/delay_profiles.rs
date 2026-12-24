use super::includes;
use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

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
