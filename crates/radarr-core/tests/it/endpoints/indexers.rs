use super::{Matching, requests_matching};
use crate::common;

use radarr_core::providers::Indexer;
use radarr_core::testing::Canned;
use radarr_core::{Method, models};

#[tokio::test]
async fn indexers_list_parses_collection() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer",
        Canned::json(&common::fixture("indexer_list/newznab_and_rarbg")),
    );

    let indexers = client.providers::<Indexer>().list().await.unwrap();
    assert_eq!(
        indexers,
        serde_json::from_value::<Vec<models::IndexerResource>>(serde_json::json!([
            {"id": 1, "name": "Newznab", "implementation": "Newznab", "protocol": "usenet"},
            {"id": 2, "name": "Rarbg", "implementation": "Torznab", "protocol": "torrent"}
        ]))
        .unwrap()
    );
    assert_eq!(indexers.len(), 2);
    assert_eq!(indexers[0].name, Some("Newznab".to_string()));
    common::assert_query(&server, "GET", "/api/v3/indexer", &[]);
}

#[tokio::test]
async fn indexer_get_stays_faithful_to_raw_secret() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/1",
        Canned::json(&common::fixture("indexer/raw_secret")),
    );

    let indexer = client
        .providers::<Indexer>()
        .get(common::id(1))
        .await
        .unwrap();
    assert_eq!(
        indexer,
        serde_json::from_value::<models::IndexerResource>(serde_json::json!({
            "id": 1,
            "name": "Newznab",
            "fields": [{"name": "apiKey", "value": "secret", "privacy": "apiKey"}]
        }))
        .unwrap()
    );
    let fields = indexer.fields.unwrap();
    assert_eq!(fields[0].value, Some(serde_json::json!("secret")));
    common::assert_query(&server, "GET", "/api/v3/indexer/1", &[]);
}

#[tokio::test]
async fn indexer_schema_parses_templates() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/schema",
        Canned::json(&common::fixture("indexer_list/schema_templates")),
    );

    let templates = client.providers::<Indexer>().schema().await.unwrap();
    assert_eq!(templates, serde_json::from_value::<Vec<models::IndexerResource>>(serde_json::json!([
            {"implementation": "Newznab", "configContract": "NewznabSettings", "protocol": "usenet"},
            {"implementation": "Torznab", "configContract": "TorznabSettings", "protocol": "torrent"}
        ])).unwrap());
    assert_eq!(templates.len(), 2);
    assert_eq!(templates[0].implementation, Some("Newznab".to_string()));
    common::assert_query(&server, "GET", "/api/v3/indexer/schema", &[]);
}

#[tokio::test]
async fn indexer_delete_issues_delete() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/indexer/7", Canned::ok());

    client
        .providers::<Indexer>()
        .delete(common::id(7))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/indexer/7", &[]);
}

#[tokio::test]
async fn indexer_test_valid_returns_ok() {
    let (server, client) = common::server();
    // Testing an indexer fetches it first, then POSTs it to /test.
    server.respond(
        Method::GET,
        "/api/v3/indexer/1",
        Canned::json(&serde_json::json!({"id": 1, "name": "Newznab"})),
    );
    let expected_body_1 = serde_json::json!({"id": 1, "name": "Newznab"});
    server.respond(Method::POST, "/api/v3/indexer/test", Canned::ok());

    let result = client
        .providers::<Indexer>()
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
    common::assert_query(&server, "GET", "/api/v3/indexer/1", &[]);
    common::assert_query(&server, "POST", "/api/v3/indexer/test", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/indexer/test")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/indexer/test"
    );
}

#[tokio::test]
async fn indexer_test_invalid_parses_validation_failures() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/2",
        Canned::json(&serde_json::json!({"id": 2, "name": "Bad"})),
    );
    let expected_body_1 = serde_json::json!({"id": 2, "name": "Bad"});
    // `isWarning` is not in Radarr's OpenAPI document; Radarr sends it and the
    // decode reads it.
    server.respond(Method::POST, "/api/v3/indexer/test", Canned::status(400).with_json(&serde_json::json!([
            {"propertyName": "url", "errorMessage": "Check URL", "severity": "warning", "isWarning": true},
            {"propertyName": "apiKey", "errorMessage": "Unable to connect", "severity": "error"}
        ])));

    let result = client
        .providers::<Indexer>()
        .test(common::id(2))
        .await
        .unwrap();
    assert!(!result.is_valid);
    assert_eq!(result.validation_failures.len(), 2);
    assert_eq!(result.validation_failures[1].property_name, "apiKey");
    assert_eq!(
        result.validation_failures[1].error_message,
        "Unable to connect"
    );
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
                    property_name: "apiKey".to_string(),
                    error_message: "Unable to connect".to_string(),
                    severity: "error".to_string(),
                    is_warning: false
                }
            ]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/indexer/2", &[]);
    common::assert_query(&server, "POST", "/api/v3/indexer/test", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/indexer/test")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/indexer/test"
    );
}

#[tokio::test]
async fn indexer_testall_backfills_names_from_indexer_list() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/indexer/testall",
        Canned::json(&serde_json::json!([
            {"id": 4, "isValid": true, "validationFailures": []},
            {"id": 9, "isValid": true, "validationFailures": []}
        ])),
    );
    server.respond(
        Method::GET,
        "/api/v3/indexer",
        Canned::json(&serde_json::json!([
            {"id": 4, "name": "NZBgeek"}
        ])),
    );

    let results = client.providers::<Indexer>().test_all().await.unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].name, "NZBgeek");
    assert_eq!(results[1].name, ""); // id not in the list stays blank

    assert_eq!(
        results,
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(4),
                name: "NZBgeek".to_string(),
                is_valid: true,
                validation_failures: vec![]
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(9),
                name: String::new(),
                is_valid: true,
                validation_failures: vec![]
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/indexer/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/indexer", &[]);
}

#[tokio::test]
async fn indexer_testall_without_blank_names_skips_list() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/indexer/testall",
        Canned::json(&common::fixture("provider_test_all_list/empty")),
    );
    server.respond(
        Method::GET,
        "/api/v3/indexer",
        Canned::json(&serde_json::json!([])),
    );
    let result = common::client(&server)
        .providers::<Indexer>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(result, Vec::new());
    common::assert_query(&server, "POST", "/api/v3/indexer/testall", &[]);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/indexer/testall",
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
            "/api/v3/indexer",
            &Matching {
                ..Matching::default()
            }
        ),
        0
    );
}
