use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

#[tokio::test]
async fn backups_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 1, "name": "radarr_backup.zip", "type": "scheduled"},
        {"id": 0, "name": "older_backup.zip", "type": "manual"}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/system/backup",
        Canned::status(200).with_json(&fixture),
    );
    let backups = common::client(&server).backups().list().await.unwrap();
    assert_eq!(backups.len(), 2);
    assert_eq!(backups[0].id, Some(common::id(1)));
    assert_eq!(
        backups,
        serde_json::from_value::<Vec<models::BackupResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/system/backup", &[]);
}

#[tokio::test]
async fn backup_delete_targets_id() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::DELETE,
        "/api/v3/system/backup/3",
        Canned::status(200),
    );
    common::client(&server)
        .backups()
        .delete(common::id(3))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/system/backup/3", &[]);
}
