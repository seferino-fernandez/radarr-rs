use crate::common;

use radarr_core::Method;
use radarr_core::providers::DownloadClient;
use radarr_core::testing::Canned;

#[tokio::test]
async fn download_clients_list_parses_collection() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/downloadclient",
        Canned::json(&common::fixture(
            "download_client_list/transmission_and_sabnzbd",
        )),
    );

    let clients = client.providers::<DownloadClient>().list().await.unwrap();
    common::assert_decoded(
        &clients,
        &common::fixture("download_client_list/transmission_and_sabnzbd"),
    );
    assert_eq!(clients.len(), 2);
    assert_eq!(clients[1].name, Some("sab".to_string()));
    common::assert_query(&server, "GET", "/api/v3/downloadclient", &[]);
}

#[tokio::test]
async fn download_client_testall_parses_per_provider_results() {
    let (server, client) = common::server();
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::json(&common::fixture("provider_test_all/two_valid")),
    );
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
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].name, "SABnzbd");
    assert_eq!(results[1].name, "qBittorrent");
    assert!(results[0].is_valid);
    assert!(results[1].is_valid);

    assert_eq!(
        common::values(results),
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(1),
                name: "SABnzbd".to_string(),
                is_valid: true,
                validation_failures: vec![],
                extra: radarr_core::models::UnknownFields::default(),
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(2),
                name: "qBittorrent".to_string(),
                is_valid: true,
                validation_failures: vec![],
                extra: radarr_core::models::UnknownFields::default(),
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/downloadclient", &[]);
}

#[tokio::test]
async fn download_client_testall_400_with_results_returns_per_provider_results() {
    let (server, client) = common::server();
    server.respond(Method::POST, "/api/v3/downloadclient/testall", Canned::status(400).with_json(&serde_json::json!([
            {"id": 1, "isValid": true, "validationFailures": []},
            {"id": 2, "isValid": false, "validationFailures": [
                {"propertyName": "Host", "errorMessage": "Unable to connect to qBittorrent", "severity": "error"}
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
    assert_eq!(results.len(), 2);
    assert!(results[0].is_valid);
    assert_eq!(results[1].name, "qBittorrent");
    assert!(!results[1].is_valid);
    assert_eq!(results[1].validation_failures[0].property_name, "Host");
    assert_eq!(results[1].validation_failures[0].severity, "error");
    assert!(!results[1].validation_failures[0].is_warning);

    assert_eq!(
        common::values(results),
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(1),
                name: "SABnzbd".to_string(),
                is_valid: true,
                validation_failures: vec![],
                extra: radarr_core::models::UnknownFields::default(),
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(2),
                name: "qBittorrent".to_string(),
                is_valid: false,
                validation_failures: vec![radarr_core::client::ProviderValidationFailure {
                    property_name: "Host".to_string(),
                    error_message: "Unable to connect to qBittorrent".to_string(),
                    severity: "error".to_string(),
                    is_warning: false,
                    extra: radarr_core::models::UnknownFields::default(),
                }],
                extra: radarr_core::models::UnknownFields::default(),
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/downloadclient", &[]);
}

#[tokio::test]
async fn download_client_get_parses_resource() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!({"id":13,"name":"qBit","enable":true});
    server.respond(
        Method::GET,
        "/api/v3/downloadclient/13",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .providers::<DownloadClient>()
        .get(common::id(13))
        .await
        .unwrap();
    common::assert_decoded(&result, &fixture);
    common::assert_query(&server, "GET", "/api/v3/downloadclient/13", &[]);
}

#[tokio::test]
async fn download_client_schema_parses_templates() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([{"implementation":"QBittorrent","name":"qBit"},{"implementation":"Sabnzbd","name":"SAB"}]);
    server.respond(
        Method::GET,
        "/api/v3/downloadclient/schema",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .providers::<DownloadClient>()
        .schema()
        .await
        .unwrap();
    common::assert_decoded(&result, &fixture);
    common::assert_query(&server, "GET", "/api/v3/downloadclient/schema", &[]);
}

#[tokio::test]
async fn download_client_delete_targets_id() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::DELETE,
        "/api/v3/downloadclient/13",
        Canned::status(200),
    );
    common::client(&server)
        .providers::<DownloadClient>()
        .delete(common::id(13))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/downloadclient/13", &[]);
}

#[tokio::test]
async fn download_client_test_posts_resource_and_returns_valid() {
    let server = radarr_core::testing::InMemory::new();
    let fixture =
        serde_json::json!({"id":13,"name":"qBit","fields":[{"name":"host","value":"localhost"}]});
    server.respond(
        Method::GET,
        "/api/v3/downloadclient/13",
        Canned::status(200).with_json(&fixture),
    );
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/test",
        Canned::status(200),
    );
    let sent_body_5 = fixture.clone();
    let result = common::client(&server)
        .providers::<DownloadClient>()
        .test(common::id(13))
        .await
        .unwrap();
    assert_eq!(
        result,
        radarr_core::client::ProviderTestResult {
            is_valid: true,
            validation_failures: vec![]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/downloadclient/13", &[]);
    common::assert_query(&server, "POST", "/api/v3/downloadclient/test", &[]);
    common::assert_body(
        &server,
        &Method::POST,
        "/api/v3/downloadclient/test",
        &sent_body_5,
    );
}

#[tokio::test]
async fn download_client_testall_without_blank_names_skips_list() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/downloadclient/testall",
        Canned::json(&common::fixture("provider_test_all_list/empty")),
    );
    server.respond(
        Method::GET,
        "/api/v3/downloadclient",
        Canned::json(&serde_json::json!([])),
    );
    let result = common::client(&server)
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(result, Vec::new());
    common::assert_query(&server, "POST", "/api/v3/downloadclient/testall", &[]);
    assert_eq!(server.requests().len(), 1);
    common::assert_count(&server, &Method::GET, "/api/v3/downloadclient", 0);
}
