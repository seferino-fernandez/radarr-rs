use super::{Matching, requests_matching};
use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Error, Method, models};

#[tokio::test]
async fn system_status_sends_api_key_and_parses() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/system/status",
        Canned::json(&serde_json::json!({"appName": "Radarr", "version": "5.0.0"})),
    );

    let status = client.system().status().await.unwrap();
    assert_eq!(status.app_name, Some("Radarr".to_string()));
    assert_eq!(status.version, Some("5.0.0".to_string()));
    common::assert_query(&server, "GET", "/api/v3/system/status", &[]);
}

#[tokio::test]
async fn system_status_types_is_containerized() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/system/status",
        Canned::json(&serde_json::json!({
            "appName": "Radarr",
            "isDocker": true,
            "isContainerized": true
        })),
    );

    let status = client.system().status().await.unwrap();
    assert_eq!(status.is_containerized, Some(true));
    assert!(status.extra.get("isContainerized").is_none());
    common::assert_query(&server, "GET", "/api/v3/system/status", &[]);
}

#[tokio::test]
async fn system_status_parses_unknown_enum_value() {
    let server = radarr_core::testing::InMemory::new();
    // The authentication value is one Radarr's OpenAPI document does not list,
    // on purpose.
    server.respond(
        Method::GET,
        "/api/v3/system/status",
        Canned::status(200).with_json(&serde_json::json!({
            "appName": "Radarr",
            "version": "6.0.0",
            "authentication": "someFutureAuth"
        })),
    );
    let status = common::client(&server).system().status().await.unwrap();
    assert!(matches!(
        status.authentication,
        Some(models::AuthenticationType::Other(ref raw)) if raw == "someFutureAuth"
    ));
    common::assert_query(&server, "GET", "/api/v3/system/status", &[]);
}

#[tokio::test]
async fn updates_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 1, "version": "5.1"},
        {"id": 0, "version": "4.9"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/update",
        Canned::status(200).with_json(&fixture),
    );
    let updates = common::client(&server).system().updates().await.unwrap();
    assert_eq!(updates.len(), 2);
    assert_eq!(updates[0].version, Some("5.1".to_string()));
    assert_eq!(
        updates,
        serde_json::from_value::<Vec<models::UpdateResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/update", &[]);
}

#[tokio::test]
async fn tasks_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 1, "name": "HousekeepingTask", "taskName": "Housekeeping"},
        {"id": 0, "name": "BackupTask", "taskName": "Backup"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/system/task",
        Canned::status(200).with_json(&fixture),
    );
    let tasks = common::client(&server).system().tasks().await.unwrap();
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].id, Some(common::id(1)));
    assert_eq!(
        tasks,
        serde_json::from_value::<Vec<models::TaskResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/system/task", &[]);
}

#[tokio::test]
async fn task_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/system/task/1",
        Canned::json(&serde_json::json!({
            "id": 1, "name": "HousekeepingTask", "taskName": "Housekeeping"
        })),
    );
    let task = common::client(&server)
        .system()
        .task(common::id(1))
        .await
        .unwrap();
    assert_eq!(task.id, Some(common::id(1)));
    common::assert_query(&server, "GET", "/api/v3/system/task/1", &[]);
}

#[tokio::test]
async fn ping_uses_root_path() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/ping",
        Canned::json(&serde_json::json!({ "status": "OK" })),
    );
    let ping = common::client(&server).system().ping().await.unwrap();
    assert_eq!(ping.status, Some("OK".to_string()));
    common::assert_query(&server, "GET", "/ping", &[]);
}

#[tokio::test]
async fn api_info_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api",
        Canned::json(&serde_json::json!({ "current": "v3" })),
    );
    let info = common::client(&server).system().api_info().await.unwrap();
    assert_eq!(info.current, Some("v3".to_string()));
    common::assert_query(&server, "GET", "/api", &[]);
}

#[tokio::test]
async fn ping_status_tolerates_non_json_body() {
    // A reverse proxy can answer `/ping` with an HTML page; `ping_status` must
    // report the HTTP status without failing to deserialize.
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/ping",
        Canned::status(200)
            .body("<html>alive</html>")
            .header("content-type", "text/html"),
    );

    let status = common::client(&server)
        .system()
        .ping_status()
        .await
        .unwrap();
    assert_eq!(status, 200);
}

#[tokio::test]
async fn ping_status_reports_error_status() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::GET, "/ping", Canned::status(503));

    let status = common::client(&server)
        .system()
        .ping_status()
        .await
        .unwrap();
    assert_eq!(status, 503);
}

#[tokio::test]
async fn ping_status_maps_429_to_rate_limited() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/ping",
        Canned::status(429).header("Retry-After", "17"),
    );

    let err = common::client(&server)
        .system()
        .ping_status()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(17)
        ),
        "{err:?}"
    );
    common::assert_query(&server, "GET", "/ping", &[]);
}

#[tokio::test]
async fn health_parses_collection_in_server_order() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 9, "source": "IndexerStatusCheck", "type": "warning", "message": "Indexer unavailable"},
        {"id": 2, "source": "DiskSpaceCheck", "type": "error", "message": "Low disk space"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/health",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server).system().health().await.unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::HealthResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/health", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/health",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn disk_space_parses_collection_in_server_order() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 9, "path": "/mnt/z", "freeSpace": 300, "totalSpace": 900},
        {"id": 2, "path": "/mnt/a", "freeSpace": 100, "totalSpace": 800}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/diskspace",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server).system().disk_space().await.unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::DiskSpaceResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/diskspace", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/diskspace",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
}
