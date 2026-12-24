use crate::common;

use radarr_core::providers::{DownloadClient, Indexer};
use radarr_core::testing::Canned;
use radarr_core::{Error, Method};

#[tokio::test]
async fn an_oversized_provider_test_failure_body_is_an_api_error() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/2",
        Canned::json(&serde_json::json!({"id": 2, "name": "Bad"})),
    );
    let failure = serde_json::json!({"propertyName": "url", "errorMessage": "x".repeat(512)});
    let failures = serde_json::Value::Array(vec![failure; 32]);
    server.respond(
        Method::POST,
        "/api/v3/indexer/test",
        Canned::status(400).with_json(&failures),
    );

    let error = client
        .providers::<Indexer>()
        .test(common::id(2))
        .await
        .unwrap_err();
    let Error::Api(api) = error else {
        panic!("expected an API error, got {error:?}");
    };
    assert_eq!(api.status(), 400);
    assert_eq!(
        api.message(),
        "upstream error response exceeded the 8192-byte limit"
    );
}

#[tokio::test]
async fn a_provider_test_failure_body_of_exactly_the_cap_is_read() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/2",
        Canned::json(&serde_json::json!({"id": 2, "name": "Bad"})),
    );
    let empty = serde_json::json!([{"propertyName": "url", "errorMessage": ""}]);
    let message = "x".repeat(8192 - empty.to_string().len());
    let failures = serde_json::json!([{"propertyName": "url", "errorMessage": message}]);
    assert_eq!(failures.to_string().len(), 8192);
    server.respond(
        Method::POST,
        "/api/v3/indexer/test",
        Canned::status(400).body(failures.to_string()),
    );

    let result = client
        .providers::<Indexer>()
        .test(common::id(2))
        .await
        .unwrap();
    assert!(!result.is_valid);
    assert_eq!(result.validation_failures[0].error_message, message);
}

#[tokio::test]
async fn provider_testall_400_without_results_array_is_api_error() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::status(400).with_json(&serde_json::json!({"message": "boom"})),
    );

    let err = client
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("expected Error::Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    assert!(message.contains("boom"));
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
}

#[tokio::test]
async fn provider_testall_400_with_non_results_array_is_api_error() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::status(400).with_json(&serde_json::json!([
            {"propertyName": "Name", "errorMessage": "Should be unique"}
        ])),
    );

    let err = client
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("expected Error::Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    assert!(message.contains("Should be unique"));
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
}

#[tokio::test]
async fn provider_testall_parses_null_failures_severity_and_is_warning() {
    let (server, client) = common::server();
    // `isWarning` is not in Radarr's OpenAPI document; Radarr sends it and the
    // decode reads it.
    server.respond(Method::POST, "/api/v3/downloadclient/testall", Canned::status(400).with_json(&serde_json::json!([
            {"id": 1, "isValid": true, "validationFailures": null},
            {"id": 2, "isValid": false, "validationFailures": [
                {"propertyName": "Category", "errorMessage": "Category does not exist", "severity": "warning", "isWarning": true},
                {"propertyName": "Host", "errorMessage": "Unable to connect"}
            ]}
        ])));
    server.respond(
        Method::GET,
        "/api/v3/downloadclient",
        Canned::json(&common::fixture(
            "download_client_list/sabnzbd_and_qbittorrent",
        )),
    );

    let results = client
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(
        results[0].validation_failures,
        [] as [radarr_core::client::ProviderValidationFailure; 0]
    );
    let failures = &results[1].validation_failures;
    assert_eq!(failures.len(), 2);
    assert_eq!(failures[0].severity, "warning");
    assert!(failures[0].is_warning);
    assert_eq!(failures[1].severity, "");
    assert!(!failures[1].is_warning);

    assert_eq!(
        results,
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(1),
                name: "SABnzbd".to_string(),
                is_valid: true,
                validation_failures: vec![]
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(2),
                name: "qBittorrent".to_string(),
                is_valid: false,
                validation_failures: vec![
                    radarr_core::client::ProviderValidationFailure {
                        property_name: "Category".to_string(),
                        error_message: "Category does not exist".to_string(),
                        severity: "warning".to_string(),
                        is_warning: true
                    },
                    radarr_core::client::ProviderValidationFailure {
                        property_name: "Host".to_string(),
                        error_message: "Unable to connect".to_string(),
                        severity: String::new(),
                        is_warning: false
                    }
                ]
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/downloadclient", &[]);
}

#[tokio::test]
async fn provider_testall_reads_is_warning_from_custom_state() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::status(400).with_json(&serde_json::json!([
            {"id": 2, "isValid": false, "validationFailures": [
                {
                    "propertyName": "TvCategory",
                    "errorMessage": "Category does not exist",
                    "severity": "error",
                    "customState": {"isWarning": true}
                },
                {
                    "propertyName": "Host",
                    "errorMessage": "Unable to connect",
                    "severity": "error",
                    "customState": null
                }
            ]}
        ])),
    );
    server.respond(
        Method::GET,
        "/api/v3/downloadclient",
        Canned::json(&serde_json::json!([
            {"id": 2, "name": "qBittorrent"}
        ])),
    );

    let results = client
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    let failures = &results[0].validation_failures;
    assert_eq!(failures[0].severity, "error");
    assert!(failures[0].is_warning);
    assert_eq!(failures[1].severity, "error");
    assert!(!failures[1].is_warning);

    assert_eq!(
        results,
        vec![radarr_core::client::ProviderTestAllResult {
            id: common::id(2),
            name: "qBittorrent".to_string(),
            is_valid: false,
            validation_failures: vec![
                radarr_core::client::ProviderValidationFailure {
                    property_name: "TvCategory".to_string(),
                    error_message: "Category does not exist".to_string(),
                    severity: "error".to_string(),
                    is_warning: true
                },
                radarr_core::client::ProviderValidationFailure {
                    property_name: "Host".to_string(),
                    error_message: "Unable to connect".to_string(),
                    severity: "error".to_string(),
                    is_warning: false
                }
            ]
        }]
    );
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/downloadclient", &[]);
}

#[tokio::test]
async fn provider_test_429_maps_to_rate_limited() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/1",
        Canned::json(&serde_json::json!({"id": 1})),
    );
    let expected_body_1 = serde_json::json!({"id": 1});
    server.respond(Method::POST, "/api/v3/indexer/test", Canned::status(429));

    let err = client
        .providers::<Indexer>()
        .test(common::id(1))
        .await
        .unwrap_err();
    assert!(matches!(err, Error::RateLimited { .. }));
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
