//! Offline integration tests for
//! [`Commands::run`](radarr_core::client::Commands::run) with canned responses.

use crate::common;

use radarr_core::Error;
use radarr_core::Method;
use radarr_core::testing::{Canned, InMemory};

/// The `CommandResource` Radarr returns with its 201 for a queued command.
fn queued_command(id: i32, name: &str) -> serde_json::Value {
    serde_json::json!({
    "id": id,
    "name": name,
    "commandName": name,
    "body": {"name": name, "sendUpdatesToClient": false},
    "priority": "normal",
    "status": "queued",
    "result": "unknown",
    "queued": "2026-10-24T10:00:00Z",
    "trigger": "manual",
    "sendUpdatesToClient": false,
    "updateScheduledTask": true
    })
}

/// Queues a response that must never be used, for validation that fails
/// before any request.
fn mount_unreachable(server: &InMemory) {
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&queued_command(1, "Backup")),
    );
}

#[tokio::test]
async fn without_a_body_sends_only_the_name() {
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&queued_command(41, "Backup")),
    );

    let command = common::client(&server)
        .commands()
        .run("Backup", None)
        .await
        .unwrap();

    assert_eq!(command.id, Some(common::id(41)));
    assert_eq!(command.name, Some("Backup".to_owned()));
    assert_eq!(
        command.trigger,
        Some(radarr_core::models::CommandTrigger::Manual)
    );
    assert_eq!(
        command.status,
        Some(radarr_core::models::CommandStatus::Queued)
    );
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    common::assert_body(
        &server,
        &Method::POST,
        "/api/v3/command",
        &serde_json::json!({"name": "Backup"}),
    );
    common::assert_count(&server, &Method::POST, "/api/v3/command", 1);
}

#[tokio::test]
async fn body_keys_are_sent_at_the_top_level_next_to_the_name() {
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&queued_command(42, "DownloadedMoviesScan")),
    );

    let command = common::client(&server)
        .commands()
        .run(
            "DownloadedMoviesScan",
            Some(serde_json::json!({"path": "/downloads"})),
        )
        .await
        .unwrap();

    assert_eq!(command.id, Some(common::id(42)));
    assert_eq!(command.name, Some("DownloadedMoviesScan".to_owned()));
    assert_eq!(
        command.status,
        Some(radarr_core::models::CommandStatus::Queued)
    );
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    common::assert_body(
        &server,
        &Method::POST,
        "/api/v3/command",
        &serde_json::json!({
            "name": "DownloadedMoviesScan",
            "path": "/downloads"
        }),
    );
    common::assert_count(&server, &Method::POST, "/api/v3/command", 1);
}

#[tokio::test]
async fn a_body_name_matching_the_command_name_is_accepted() {
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&queued_command(43, "ImportListSync")),
    );

    let command = common::client(&server)
        .commands()
        .run(
            "ImportListSync",
            Some(serde_json::json!({"name": "ImportListSync", "definitionId": 3})),
        )
        .await
        .unwrap();
    assert_eq!(command.id, Some(common::id(43)));
    assert_eq!(command.name, Some("ImportListSync".to_owned()));
    assert_eq!(
        command.status,
        Some(radarr_core::models::CommandStatus::Queued)
    );
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    common::assert_body(
        &server,
        &Method::POST,
        "/api/v3/command",
        &serde_json::json!({"name": "ImportListSync", "definitionId": 3}),
    );
    common::assert_count(&server, &Method::POST, "/api/v3/command", 1);
}

#[tokio::test]
async fn a_non_object_body_fails_before_any_request() {
    let server = InMemory::new();
    mount_unreachable(&server);
    let client = common::client(&server);

    for body in [
        serde_json::json!([1, 2]),
        serde_json::json!("path"),
        serde_json::json!(7),
        serde_json::json!(true),
        serde_json::Value::Null,
    ] {
        let error = client
            .commands()
            .run("Backup", Some(body.clone()))
            .await
            .unwrap_err();
        let Error::InvalidInput { message, .. } = error else {
            panic!("expected Error::InvalidInput for {body}, got {error:?}");
        };
        assert!(message.contains("JSON object"), "{message}");
    }
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn a_conflicting_body_name_fails_before_any_request() {
    let server = InMemory::new();
    mount_unreachable(&server);

    let error = common::client(&server)
        .commands()
        .run(
            "Backup",
            Some(serde_json::json!({"name": "DeleteLogFiles"})),
        )
        .await
        .unwrap_err();

    let Error::InvalidInput { message, .. } = error else {
        panic!("expected Error::InvalidInput, got {error:?}");
    };
    assert!(message.contains("DeleteLogFiles"), "{message}");
    assert!(message.contains("Backup"), "{message}");
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn a_radarr_error_surfaces_with_its_status_and_raw_body() {
    let server = InMemory::new();
    let raw = r#"{"message":"Sequence contains no matching element"}"#;
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(500).text(raw),
    );

    let error = common::client(&server)
        .commands()
        .run("NotACommand", None)
        .await
        .unwrap_err();

    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 500);
    assert_eq!(message, raw);
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    common::assert_body(
        &server,
        &Method::POST,
        "/api/v3/command",
        &serde_json::json!({"name": "NotACommand"}),
    );
    common::assert_count(&server, &Method::POST, "/api/v3/command", 1);
}
