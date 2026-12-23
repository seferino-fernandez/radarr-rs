//! Offline integration tests for provider bulk edits through `RadarrClient`.

use crate::common;

use radarr_core::Method;
use radarr_core::models;
use radarr_core::providers::{DownloadClient, ImportList, Indexer};
use radarr_core::testing::{Canned, InMemory};

#[tokio::test]
async fn indexer_bulk_update_returns_each_updated_resource() {
    let server = InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/indexer/bulk",
        Canned::status(202).with_json(&common::fixture("indexer_list/newznab_and_torznab")),
    );

    let updated = common::client(&server)
        .providers::<Indexer>()
        .bulk_edit(models::IndexerBulkResource {
            ids: Some(vec![common::id(3), common::id(4)]),
            ..Default::default()
        })
        .await
        .unwrap();

    assert_eq!(updated.len(), 2);
    assert_eq!(updated[0].id, Some(common::id(3)));
    assert_eq!(updated[1].id, Some(common::id(4)));
    assert_eq!(
        updated,
        serde_json::from_value::<Vec<models::IndexerResource>>(common::fixture(
            "indexer_list/newznab_and_torznab"
        ))
        .unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/indexer/bulk", &[]);
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/indexer/bulk",
        &serde_json::json!({"ids": [3, 4]}),
    );
}

#[tokio::test]
async fn download_client_bulk_update_returns_each_updated_resource() {
    let server = InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/downloadclient/bulk",
        Canned::status(202).with_json(&common::fixture(
            "download_client_list/qbittorrent_and_sabnzbd",
        )),
    );

    let updated = common::client(&server)
        .providers::<DownloadClient>()
        .bulk_edit(models::DownloadClientBulkResource {
            ids: Some(vec![common::id(5), common::id(6)]),
            ..Default::default()
        })
        .await
        .unwrap();

    assert_eq!(updated.len(), 2);
    assert_eq!(updated[0].id, Some(common::id(5)));
    assert_eq!(updated[1].id, Some(common::id(6)));
    assert_eq!(
        updated,
        serde_json::from_value::<Vec<models::DownloadClientResource>>(common::fixture(
            "download_client_list/qbittorrent_and_sabnzbd"
        ))
        .unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/downloadclient/bulk", &[]);
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/downloadclient/bulk",
        &serde_json::json!({"ids": [5, 6]}),
    );
}

#[tokio::test]
async fn import_list_bulk_update_returns_each_updated_resource() {
    let server = InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/importlist/bulk",
        Canned::status(202).with_json(&common::fixture("import_list_list/trakt")),
    );

    let updated = common::client(&server)
        .providers::<ImportList>()
        .bulk_edit(models::ImportListBulkResource {
            ids: Some(vec![common::id(7), common::id(8)]),
            ..Default::default()
        })
        .await
        .unwrap();

    assert_eq!(updated.len(), 2);
    assert_eq!(updated[0].id, Some(common::id(7)));
    assert_eq!(updated[1].id, Some(common::id(8)));
    assert_eq!(
        updated,
        serde_json::from_value::<Vec<models::ImportListResource>>(common::fixture(
            "import_list_list/trakt"
        ))
        .unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/importlist/bulk", &[]);
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/importlist/bulk",
        &serde_json::json!({"ids": [7, 8]}),
    );
}
