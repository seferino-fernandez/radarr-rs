use super::includes;
use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Error, Method, models};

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
