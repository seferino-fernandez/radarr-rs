use std::assert_matches;

use crate::common;

use radarr_core::models::UnknownFields;
use radarr_core::providers::{DownloadClient, Indexer};
use radarr_core::testing::Canned;
use radarr_core::{Error, Method};

#[tokio::test]
async fn a_long_provider_test_failure_body_is_read_whole() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/indexer/2",
        Canned::json(&serde_json::json!({"id": 2, "name": "Bad"})),
    );
    let message = "x".repeat(512);
    let failure = serde_json::json!({"propertyName": "url", "errorMessage": message});
    server.respond(
        Method::POST,
        "/api/v3/indexer/test",
        Canned::status(400).with_json(&serde_json::Value::Array(vec![failure; 32])),
    );

    let result = client
        .providers::<Indexer>()
        .test(common::id(2))
        .await
        .unwrap();
    assert!(!result.is_valid);
    assert_eq!(result.validation_failures.len(), 32);
    assert_eq!(result.validation_failures[31].error_message, message);
}

#[tokio::test]
async fn provider_test_400_without_a_failures_array_is_an_api_error() {
    for body in [
        r#"{"message": "disk is full"}"#,
        "<html>disk is full</html>",
    ] {
        let (server, client) = common::server();
        server.respond(
            Method::GET,
            "/api/v3/indexer/2",
            Canned::json(&serde_json::json!({"id": 2})),
        );
        server.respond(
            Method::POST,
            "/api/v3/indexer/test",
            Canned::status(400).text(body),
        );

        let err = client
            .providers::<Indexer>()
            .test(common::id(2))
            .await
            .unwrap_err();
        let Error::Api(api) = err else {
            panic!("expected Error::Api, got {err:?}");
        };
        assert_eq!((api.status(), api.message()), (400, body));
        common::assert_count(&server, &Method::POST, "/api/v3/indexer/test", 1);
    }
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
        common::values(results),
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(1),
                name: "SABnzbd".to_string(),
                is_valid: true,
                validation_failures: vec![],
                extra: UnknownFields::default(),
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
                        is_warning: true,
                        extra: UnknownFields::default(),
                    },
                    radarr_core::client::ProviderValidationFailure {
                        property_name: "Host".to_string(),
                        error_message: "Unable to connect".to_string(),
                        severity: String::new(),
                        is_warning: false,
                        extra: UnknownFields::default(),
                    }
                ],
                extra: UnknownFields::default(),
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/downloadclient", &[]);
}

#[tokio::test]
async fn provider_testall_results_survive_a_failed_name_lookup() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::json(&serde_json::json!([{"id": 1, "isValid": true}])),
    );
    server.respond(Method::GET, "/api/v3/downloadclient", Canned::status(503));

    let results = client
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(
        common::values(results),
        [radarr_core::client::ProviderTestAllResult {
            id: common::id(1),
            name: String::new(),
            is_valid: true,
            validation_failures: vec![],
            extra: UnknownFields::default(),
        }]
    );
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
                },
                {
                    "propertyName": "Port",
                    "errorMessage": "Unusual port",
                    "isWarning": false,
                    "customState": {"isWarning": true}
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
    assert!(!failures[2].is_warning, "the top-level flag wins");

    let kept = |index: usize| failures[index].extra.get("customState");
    assert_eq!(kept(0), Some(&serde_json::json!({"isWarning": true})));
    assert_eq!(kept(1), Some(&serde_json::Value::Null));
    assert_eq!(results[0].name, "qBittorrent");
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
    assert_matches!(err, Error::RateLimited { .. });
    common::assert_query(&server, "GET", "/api/v3/indexer/1", &[]);
    common::assert_query(&server, "POST", "/api/v3/indexer/test", &[]);
    common::assert_body(
        &server,
        &Method::POST,
        "/api/v3/indexer/test",
        &expected_body_1,
    );
}
