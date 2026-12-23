use radarr_catalog::Operation;
use radarr_catalog::ops::backups;
use serde_json::json;

use crate::common::{self, id, sent};

#[tokio::test]
async fn delete_backup_deletes_it_and_reports_the_id() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/system/backup/1");

    let output = backups::Delete::handle(&client, id(1)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/system/backup/1", &[])]
    );
    assert_eq!(output.as_value()["backupIds"], json!([1]));
}

#[tokio::test]
async fn restore_backup_posts_the_restore_of_one_backup() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "POST",
        "/api/v3/system/backup/restore/1",
        &json!({ "restartRequired": true }),
    );

    let output = backups::Restore::handle(&client, id(1)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("POST", "/api/v3/system/backup/restore/1", &[])]
    );
    assert_eq!(output.as_value()["restartRequired"], true);
}

#[tokio::test]
async fn restore_backup_archive_refuses_a_missing_file_before_any_request() {
    let (server, client) = common::start();
    let dir = tempfile::tempdir().unwrap();

    let error = backups::RestoreArchive::handle(&client, dir.path().join("missing.zip"))
        .await
        .unwrap_err();

    assert!(error.to_string().contains("missing.zip"), "{error}");
    assert_eq!(common::received(&server), []);
}
