//! Offline integration tests for system restart and shutdown and backup
//! restore on [`RadarrClient`](radarr_core::RadarrClient) against an in-memory Radarr.

use std::assert_matches;

use crate::common;

use radarr_core::Error;
use radarr_core::Method;
use radarr_core::testing::{Canned, InMemory};

#[tokio::test]
async fn system_restart_posts_and_parses_restarting() {
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/system/restart",
        Canned::status(200).with_json(&serde_json::json!({"restarting": true})),
    );

    let response = common::client(&server).system().restart().await.unwrap();
    assert_eq!(response.restarting, Some(true));
    assert!(response.extra.is_empty());
    common::assert_query(&server, "POST", "/api/v3/system/restart", &[]);
    common::assert_count(&server, &Method::POST, "/api/v3/system/restart", 1);
}

#[tokio::test]
async fn system_shutdown_posts_and_parses_shutting_down() {
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/system/shutdown",
        Canned::status(200).with_json(&serde_json::json!({"shuttingDown": true})),
    );

    let response = common::client(&server).system().shutdown().await.unwrap();
    assert_eq!(response.shutting_down, Some(true));
    assert!(response.extra.is_empty());
    common::assert_query(&server, "POST", "/api/v3/system/shutdown", &[]);
    common::assert_count(&server, &Method::POST, "/api/v3/system/shutdown", 1);
}

#[tokio::test]
async fn backup_restore_posts_the_id_and_parses_restart_required() {
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/system/backup/restore/7",
        Canned::status(200).with_json(&serde_json::json!({"restartRequired": true})),
    );

    let response = common::client(&server)
        .backups()
        .restore(common::id(7))
        .await
        .unwrap();
    assert_eq!(response.restart_required, Some(true));
    common::assert_query(&server, "POST", "/api/v3/system/backup/restore/7", &[]);
    common::assert_count(&server, &Method::POST, "/api/v3/system/backup/restore/7", 1);
}

#[tokio::test]
async fn backup_restore_keeps_unknown_response_fields() {
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/system/backup/restore/7",
        Canned::status(200)
            .with_json(&serde_json::json!({"restartRequired": true, "futureField": "kept"})),
    );

    let response = common::client(&server)
        .backups()
        .restore(common::id(7))
        .await
        .unwrap();
    assert_eq!(
        response.extra.get("futureField"),
        Some(&serde_json::json!("kept"))
    );
    common::assert_query(&server, "POST", "/api/v3/system/backup/restore/7", &[]);
}

#[tokio::test]
async fn backup_restore_unknown_id_is_not_found() {
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/system/backup/restore/7",
        Canned::status(404),
    );

    let error = common::client(&server)
        .backups()
        .restore(common::id(7))
        .await
        .unwrap_err();
    assert!(error.is_not_found(), "{error:?}");
    assert_matches!(&error, Error::NotFound { kind: "Backup", id, .. } if id == "7");
    common::assert_query(&server, "POST", "/api/v3/system/backup/restore/7", &[]);
}

#[tokio::test]
async fn backup_restore_upload_bad_extension_surfaces_the_415_message() {
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/system/backup/restore/upload",
        Canned::status(415).with_json(&serde_json::json!({
            "message": "Invalid extension, must be one of: .zip, .db, .xml"
        })),
    );

    let error = common::client(&server)
        .backups()
        .restore_upload("backup.tar", &b"synthetic"[..])
        .await
        .unwrap_err();
    let Error::Api(api) = &error else {
        panic!("expected Error::Api, got {error:?}");
    };
    let status = api.status();
    assert_eq!(status, 415);
    assert_eq!(
        error.to_string(),
        "API error (415): Invalid extension, must be one of: .zip, .db, .xml"
    );
    common::assert_query(&server, "POST", "/api/v3/system/backup/restore/upload", &[]);
}

#[tokio::test]
async fn backup_restore_upload_missing_file_surfaces_the_400_message() {
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/system/backup/restore/upload",
        Canned::status(400).with_json(&serde_json::json!({"message": "file must be provided"})),
    );

    let error = common::client(&server)
        .backups()
        .restore_upload("backup.zip", &b""[..])
        .await
        .unwrap_err();
    let Error::Api(api) = &error else {
        panic!("expected Error::Api, got {error:?}");
    };
    let status = api.status();
    assert_eq!(status, 400);
    assert_eq!(error.to_string(), "API error (400): file must be provided");
    common::assert_query(&server, "POST", "/api/v3/system/backup/restore/upload", &[]);
}
