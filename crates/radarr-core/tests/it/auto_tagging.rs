//! Offline integration tests for auto-tagging CRUD and schema on
//! [`RadarrClient`] against an in-memory Radarr.

use crate::common;

use radarr_core::Method;
use radarr_core::testing::{Canned, InMemory};
use radarr_core::{Error, models};

fn spec_json() -> serde_json::Value {
    serde_json::json!({
        "name": "Recent",
        "implementation": "YearSpecification",
        "negate": false,
        "required": true,
        "fields": [{"name": "min", "value": 2020}, {"name": "max", "value": 2030}]
    })
}

fn auto_tagging_json(id: i32, name: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "name": name,
        "removeTagsAutomatically": true,
        "tags": [3],
        "specifications": [spec_json()]
    })
}

#[tokio::test]
async fn list_parses_the_array() {
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/autotagging",
        Canned::status(200).with_json(&serde_json::json!([
            auto_tagging_json(1, "recent"),
            auto_tagging_json(2, "kids")
        ])),
    );

    let rules = common::client(&server).auto_tagging().list().await.unwrap();
    common::assert_query(&server, "GET", "/api/v3/autotagging", &[]);
    let ids: Vec<_> = rules.iter().map(|rule| rule.id.map(i32::from)).collect();
    assert_eq!(ids, vec![Some(1), Some(2)]);
    assert_eq!(rules[0].remove_tags_automatically, Some(true));
    let specs = rules[0].specifications.clone().unwrap();
    assert_eq!(specs.len(), 1);
    assert_eq!(
        specs[0].implementation,
        Some("YearSpecification".to_string())
    );
    common::assert_count(&server, &Method::GET, "/api/v3/autotagging", 1);
}

#[tokio::test]
async fn get_fetches_by_id() {
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/autotagging/4",
        Canned::status(200).with_json(&auto_tagging_json(4, "recent")),
    );

    let rule = common::client(&server)
        .auto_tagging()
        .get(common::id(4))
        .await
        .unwrap();
    common::assert_query(&server, "GET", "/api/v3/autotagging/4", &[]);
    assert_eq!(rule.id, Some(common::id(4)));
    assert_eq!(rule.name, Some("recent".to_string()));
    assert_eq!(rule.tags, Some(vec![common::id(3)]));
    common::assert_count(&server, &Method::GET, "/api/v3/autotagging/4", 1);
}

#[tokio::test]
async fn create_sends_no_id_and_parses_the_201() {
    let mut body = auto_tagging_json(0, "recent");
    body.as_object_mut().unwrap().remove("id");
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/autotagging",
        Canned::status(201).with_json(&auto_tagging_json(7, "recent")),
    );

    let resource: models::AutoTaggingResource = serde_json::from_value(body.clone()).unwrap();
    let created = common::client(&server)
        .auto_tagging()
        .create(resource)
        .await
        .unwrap();
    common::assert_query(&server, "POST", "/api/v3/autotagging", &[]);
    assert_eq!(created.id, Some(common::id(7)));
    assert_eq!(created.name, Some("recent".to_string()));

    let sent = common::body_of(&server, &Method::POST, "/api/v3/autotagging");
    assert!(sent.get("id").is_none(), "create sent an id: {sent}");
    common::assert_body(&server, &Method::POST, "/api/v3/autotagging", &body);
    common::assert_count(&server, &Method::POST, "/api/v3/autotagging", 1);
}

#[tokio::test]
async fn update_takes_its_path_id_from_the_body_and_parses_the_202() {
    let body = auto_tagging_json(5, "renamed");
    let server = InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/autotagging/5",
        Canned::status(202).with_json(&body),
    );

    let resource: models::AutoTaggingResource = serde_json::from_value(body.clone()).unwrap();
    let updated = common::client(&server)
        .auto_tagging()
        .update(common::id(5), resource)
        .await
        .unwrap();
    common::assert_query(&server, "PUT", "/api/v3/autotagging/5", &[]);
    assert_eq!(updated.id, Some(common::id(5)));
    assert_eq!(updated.name, Some("renamed".to_string()));
    common::assert_body(&server, &Method::PUT, "/api/v3/autotagging/5", &body);
    common::assert_count(&server, &Method::PUT, "/api/v3/autotagging/5", 1);
}

#[tokio::test]
async fn update_puts_the_route_id_in_the_body() {
    let server = InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/autotagging/5",
        Canned::status(202).with_json(&serde_json::json!({"id": 5})),
    );

    let resource = models::AutoTaggingResource {
        name: Some("renamed".to_owned()),
        ..models::AutoTaggingResource::default()
    };
    common::client(&server)
        .auto_tagging()
        .update(common::id(5), resource)
        .await
        .unwrap();
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/autotagging/5",
        &serde_json::json!({"id": 5, "name": "renamed"}),
    );
    common::assert_count(&server, &Method::PUT, "/api/v3/autotagging/5", 1);
}

#[tokio::test]
async fn update_round_trips_an_unknown_top_level_field_from_get() {
    let mut stored = auto_tagging_json(6, "recent");
    stored
        .as_object_mut()
        .unwrap()
        .insert("futureSetting".to_string(), serde_json::json!({"keep": 1}));
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/autotagging/6",
        Canned::status(200).with_json(&stored),
    );
    server.respond(
        Method::PUT,
        "/api/v3/autotagging/6",
        Canned::status(202).with_json(&stored),
    );

    let client = common::client(&server);
    let rule = client.auto_tagging().get(common::id(6)).await.unwrap();
    client
        .auto_tagging()
        .update(common::id(6), rule.into_inner())
        .await
        .unwrap();
    common::assert_query(&server, "GET", "/api/v3/autotagging/6", &[]);
    common::assert_query(&server, "PUT", "/api/v3/autotagging/6", &[]);
    common::assert_count(&server, &Method::GET, "/api/v3/autotagging/6", 1);
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/autotagging/6",
        &stored.clone(),
    );
    common::assert_count(&server, &Method::PUT, "/api/v3/autotagging/6", 1);
}

#[tokio::test]
async fn schema_keeps_every_key_the_server_sends() {
    let mut template = spec_json();
    let object = template.as_object_mut().unwrap();
    object.insert("implementationName".to_string(), serde_json::json!("Year"));
    object.insert("infoLink".to_string(), serde_json::json!("https://wiki"));
    object.insert(
        "fields".to_string(),
        serde_json::json!([{
            "order": 0,
            "name": "min",
            "label": "Minimum Year",
            "value": 0,
            "type": "number",
            "futureFieldKey": ["kept"]
        }]),
    );
    let body = serde_json::json!([template]);
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/autotagging/schema",
        Canned::status(200).with_json(&body),
    );

    let schema = common::client(&server)
        .auto_tagging()
        .schema()
        .await
        .unwrap();
    common::assert_query(&server, "GET", "/api/v3/autotagging/schema", &[]);
    assert_eq!(schema.len(), 1);
    assert_eq!(
        schema[0].implementation,
        Some("YearSpecification".to_string())
    );
    assert_eq!(
        schema[0].extra.get("infoLink"),
        Some(&serde_json::json!("https://wiki"))
    );
    let fields = schema[0].fields.clone().unwrap();
    assert_eq!(
        fields[0].extra.get("futureFieldKey"),
        Some(&serde_json::json!(["kept"]))
    );
    assert_eq!(serde_json::to_value(common::values(schema)).unwrap(), body);
    common::assert_count(&server, &Method::GET, "/api/v3/autotagging/schema", 1);
}

#[tokio::test]
async fn delete_sends_delete_by_id() {
    let server = InMemory::new();
    server.respond(Method::DELETE, "/api/v3/autotagging/8", Canned::status(200));

    common::client(&server)
        .auto_tagging()
        .delete(common::id(8))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/autotagging/8", &[]);
    common::assert_count(&server, &Method::DELETE, "/api/v3/autotagging/8", 1);
}

#[tokio::test]
async fn validation_rejection_surfaces_as_api_error() {
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/autotagging",
        Canned::status(400).text("Name must be unique"),
    );

    let error = common::client(&server)
        .auto_tagging()
        .create(models::AutoTaggingResource::default())
        .await
        .unwrap_err();
    common::assert_query(&server, "POST", "/api/v3/autotagging", &[]);
    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    assert!(message.contains("Name must be unique"), "{message}");
    common::assert_count(&server, &Method::POST, "/api/v3/autotagging", 1);
}
