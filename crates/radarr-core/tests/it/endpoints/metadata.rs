use super::{Matching, requests_matching};
use crate::common;

use radarr_core::providers::Metadata;
use radarr_core::testing::Canned;
use radarr_core::{Method, models};

#[tokio::test]
async fn metadata_list_parses_collection() {
    let server = radarr_core::testing::InMemory::new();
    let reply = common::fixture("metadata_list/kodi_and_other");
    server.respond(
        Method::GET,
        "/api/v3/metadata",
        Canned::status(200).with_json(&reply),
    );

    let items = common::client(&server)
        .providers::<Metadata>()
        .list()
        .await
        .unwrap();
    assert_eq!(
        items,
        serde_json::from_value::<Vec<models::MetadataResource>>(reply).unwrap()
    );
    assert_eq!(items.len(), 2);
    assert_eq!(items[1].name, Some("Kodi".to_string()));
    assert_eq!(items[1].enable, Some(true));
    common::assert_query(&server, "GET", "/api/v3/metadata", &[]);
}

#[tokio::test]
async fn metadata_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    let reply = serde_json::json!({
        "id": 1, "name": "Kodi", "implementation": "XbmcMetadata"
    });
    server.respond(
        Method::GET,
        "/api/v3/metadata/1",
        Canned::status(200).with_json(&reply),
    );

    let item = common::client(&server)
        .providers::<Metadata>()
        .get(common::id(1))
        .await
        .unwrap();
    assert_eq!(
        item,
        serde_json::from_value::<models::MetadataResource>(reply).unwrap()
    );
    assert_eq!(item.implementation, Some("XbmcMetadata".to_string()));
    common::assert_query(&server, "GET", "/api/v3/metadata/1", &[]);
}

#[tokio::test]
async fn metadata_schema_parses_templates() {
    let server = radarr_core::testing::InMemory::new();
    let reply = common::fixture("metadata_list/schema_templates");
    server.respond(
        Method::GET,
        "/api/v3/metadata/schema",
        Canned::status(200).with_json(&reply),
    );

    let templates = common::client(&server)
        .providers::<Metadata>()
        .schema()
        .await
        .unwrap();
    assert_eq!(
        templates,
        serde_json::from_value::<Vec<models::MetadataResource>>(reply).unwrap()
    );
    assert_eq!(templates.len(), 2);
    assert_eq!(
        templates[1].implementation,
        Some("XbmcMetadata".to_string())
    );
    common::assert_query(&server, "GET", "/api/v3/metadata/schema", &[]);
}

#[tokio::test]
async fn metadata_delete_issues_delete() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::DELETE, "/api/v3/metadata/3", Canned::status(200));

    common::client(&server)
        .providers::<Metadata>()
        .delete(common::id(3))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/metadata/3", &[]);
}

#[tokio::test]
async fn metadata_test_valid_returns_ok() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/metadata/1",
        Canned::status(200).with_json(&serde_json::json!({"id": 1, "name": "Kodi"})),
    );
    server.respond(Method::POST, "/api/v3/metadata/test", Canned::status(200));

    let result = common::client(&server)
        .providers::<Metadata>()
        .test(common::id(1))
        .await
        .unwrap();
    assert!(result.is_valid);
    assert_eq!(
        result,
        radarr_core::client::ProviderTestResult {
            is_valid: true,
            validation_failures: vec![]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/metadata/1", &[]);
    common::assert_query(&server, "POST", "/api/v3/metadata/test", &[]);
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/metadata/test",
            &Matching {
                body: Some(&serde_json::json!({"id": 1, "name": "Kodi"})),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}

#[tokio::test]
async fn metadata_testall_parses_per_provider_results() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/metadata/testall",
        Canned::status(200).with_json(&common::fixture("provider_test_all_list/one_invalid")),
    );
    server.respond(
        Method::GET,
        "/api/v3/metadata",
        Canned::status(200).with_json(&serde_json::json!([
            {"id": 8, "name": "Z provider"},
            {"id": 1, "name": "Kodi"}
        ])),
    );

    let results = common::client(&server)
        .providers::<Metadata>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[1].name, "Kodi");
    assert!(results[1].is_valid);

    assert_eq!(
        results,
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(8),
                name: "Z provider".to_string(),
                is_valid: false,
                validation_failures: vec![]
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(1),
                name: "Kodi".to_string(),
                is_valid: true,
                validation_failures: vec![]
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/metadata/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/metadata", &[]);
}

#[tokio::test]
async fn metadata_testall_without_blank_names_skips_list() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/metadata/testall",
        Canned::json(&common::fixture("provider_test_all_list/empty")),
    );
    server.respond(
        Method::GET,
        "/api/v3/metadata",
        Canned::json(&serde_json::json!([])),
    );
    let result = common::client(&server)
        .providers::<Metadata>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(result, Vec::new());
    common::assert_query(&server, "POST", "/api/v3/metadata/testall", &[]);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/metadata/testall",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/metadata",
            &Matching {
                ..Matching::default()
            }
        ),
        0
    );
}
