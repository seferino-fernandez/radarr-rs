use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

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
