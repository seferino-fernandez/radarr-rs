use super::{Matching, requests_matching};
use crate::common;

use radarr_core::providers::ImportList;
use radarr_core::testing::Canned;
use radarr_core::{Error, Method, models};

#[tokio::test]
async fn import_lists_get_parses_collection() {
    let (server, client) = common::server();
    let reply = common::fixture("import_list_list/imdb_and_tmdb");
    server.respond(Method::GET, "/api/v3/importlist", Canned::json(&reply));

    let lists = client.providers::<ImportList>().list().await.unwrap();
    assert_eq!(
        lists,
        serde_json::from_value::<Vec<models::ImportListResource>>(reply).unwrap()
    );
    assert_eq!(lists.len(), 2);
    assert_eq!(lists[1].name, Some("IMDb Top 250".to_string()));
    common::assert_query(&server, "GET", "/api/v3/importlist", &[]);
}

#[tokio::test]
async fn import_list_schema_parses_templates() {
    let (server, client) = common::server();
    let reply = common::fixture("import_list_list/schema_templates");
    server.respond(
        Method::GET,
        "/api/v3/importlist/schema",
        Canned::json(&reply),
    );

    let templates = client.providers::<ImportList>().schema().await.unwrap();
    assert_eq!(
        templates,
        serde_json::from_value::<Vec<models::ImportListResource>>(reply).unwrap()
    );
    assert_eq!(templates.len(), 2);
    assert_eq!(
        templates[1].implementation,
        Some("TMDbListImport".to_string())
    );
    common::assert_query(&server, "GET", "/api/v3/importlist/schema", &[]);
}

#[tokio::test]
async fn import_list_test_reports_valid() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/importlist/1",
        Canned::json(&serde_json::json!({"id": 1, "name": "IMDb"})),
    );
    let expected_body_1 = serde_json::json!({"id": 1, "name": "IMDb"});
    server.respond(Method::POST, "/api/v3/importlist/test", Canned::ok());

    let result = client
        .providers::<ImportList>()
        .test(common::id(1))
        .await
        .unwrap();
    assert!(result.is_valid);
    assert_eq!(
        result.validation_failures,
        [] as [radarr_core::client::ProviderValidationFailure; 0]
    );
    assert_eq!(
        result,
        radarr_core::client::ProviderTestResult {
            is_valid: true,
            validation_failures: vec![]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/importlist/1", &[]);
    common::assert_query(&server, "POST", "/api/v3/importlist/test", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/importlist/test")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/importlist/test"
    );
}

#[tokio::test]
async fn import_list_test_surfaces_validation_failures() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/importlist/2",
        Canned::json(&serde_json::json!({"id": 2, "name": "Bad"})),
    );
    let expected_body_1 = serde_json::json!({"id": 2, "name": "Bad"});
    server.respond(Method::POST, "/api/v3/importlist/test", Canned::status(400).with_json(&serde_json::json!([
            {"propertyName": "url", "errorMessage": "Check URL", "severity": "warning", "isWarning": true},
            {"propertyName": "listId", "errorMessage": "Required", "severity": "error"}
        ])));

    let result = client
        .providers::<ImportList>()
        .test(common::id(2))
        .await
        .unwrap();
    assert!(!result.is_valid);
    assert_eq!(result.validation_failures.len(), 2);
    assert_eq!(result.validation_failures[1].property_name, "listId");
    assert_eq!(
        result,
        radarr_core::client::ProviderTestResult {
            is_valid: false,
            validation_failures: vec![
                radarr_core::client::ProviderValidationFailure {
                    property_name: "url".to_string(),
                    error_message: "Check URL".to_string(),
                    severity: "warning".to_string(),
                    is_warning: true
                },
                radarr_core::client::ProviderValidationFailure {
                    property_name: "listId".to_string(),
                    error_message: "Required".to_string(),
                    severity: "error".to_string(),
                    is_warning: false
                }
            ]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/importlist/2", &[]);
    common::assert_query(&server, "POST", "/api/v3/importlist/test", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/importlist/test")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/importlist/test"
    );
}

#[tokio::test]
async fn import_list_testall_parses_results() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/importlist/testall",
        Canned::json(&common::fixture("provider_test_all_list/one_invalid")),
    );
    server.respond(
        Method::GET,
        "/api/v3/importlist",
        Canned::json(&serde_json::json!([
            {"id": 8, "name": "Z provider"},
            {"id": 1, "name": "IMDb"}
        ])),
    );

    let results = client.providers::<ImportList>().test_all().await.unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[1].name, "IMDb");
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
                name: "IMDb".to_string(),
                is_valid: true,
                validation_failures: vec![]
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/importlist/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/importlist", &[]);
}

#[tokio::test]
async fn import_list_delete_succeeds() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/importlist/3", Canned::ok());

    client
        .providers::<ImportList>()
        .delete(common::id(3))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/importlist/3", &[]);
}

#[tokio::test]
async fn import_list_delete_404_maps_to_not_found() {
    let (server, client) = common::server();
    server.respond(
        Method::DELETE,
        "/api/v3/importlist/999",
        Canned::status(404),
    );

    let err = client
        .providers::<ImportList>()
        .delete(common::id(999))
        .await
        .unwrap_err();
    assert!(matches!(&err, Error::NotFound { kind: "Import list", id } if id == "999"));
    common::assert_query(&server, "DELETE", "/api/v3/importlist/999", &[]);
}

#[tokio::test]
async fn import_list_get_parses_resource() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!({"id":13,"name":"IMDb","enabled":true});
    server.respond(
        Method::GET,
        "/api/v3/importlist/13",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .providers::<ImportList>()
        .get(common::id(13))
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<models::ImportListResource>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/importlist/13", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/importlist/13",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn import_list_testall_without_blank_names_skips_list() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/importlist/testall",
        Canned::json(&common::fixture("provider_test_all_list/empty")),
    );
    server.respond(
        Method::GET,
        "/api/v3/importlist",
        Canned::json(&serde_json::json!([])),
    );
    let result = common::client(&server)
        .providers::<ImportList>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(result, Vec::new());
    common::assert_query(&server, "POST", "/api/v3/importlist/testall", &[]);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/importlist/testall",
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
            "/api/v3/importlist",
            &Matching {
                ..Matching::default()
            }
        ),
        0
    );
}
