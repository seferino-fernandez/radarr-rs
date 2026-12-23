//! Typed by-id error contracts and transport decode paths.

use crate::common;

use radarr_core::Method;
use radarr_core::client::{
    AddImportExclusion, DeleteFiles, MoveFiles, MovieHistoryQuery, QueueRemoval,
};
use radarr_core::providers::{DownloadClient, ImportList, Indexer, Metadata, Notification};
use radarr_core::testing::{Canned, InMemory};
use radarr_core::{Error, models};
use serde_json::json;

/// A request body that only carries `id`.
#[expect(
    clippy::unwrap_used,
    reason = "an object holding only an id decodes into every request body type"
)]
fn with_id<T: serde::de::DeserializeOwned>(id: i32) -> T {
    serde_json::from_value(json!({ "id": id })).unwrap()
}

macro_rules! by_id {
    ($name:ident, via $handle:ident().$op:ident, $verb:literal, $route:literal, $kind:literal, [$($arg:expr),*], $query:expr) => {
        #[tokio::test]
        async fn $name() {
            let server = InMemory::new();
            let method = Method::from_bytes($verb.as_bytes()).unwrap();
            server.respond(method.clone(), $route, Canned::status(404));
            let err = common::client(&server).$handle().$op($($arg),*).await.unwrap_err();
            assert!(err.is_not_found(), "{err:?}");
            assert!(matches!(&err, Error::NotFound { kind, id } if *kind == $kind && id == "5"), "{err:?}");
            assert_eq!(err.to_string(), concat!($kind, " 5 not found."));
            common::assert_query(&server, $verb, $route, $query);
            common::assert_count(&server, &method, $route, 1);
        }
    };
    ($name:ident, via providers::<$provider:ty>().$op:ident, $verb:literal, $route:literal, $kind:literal, [$($arg:expr),*], $query:expr) => {
        #[tokio::test]
        async fn $name() {
            let server = InMemory::new();
            let method = Method::from_bytes($verb.as_bytes()).unwrap();
            server.respond(method.clone(), $route, Canned::status(404));
            let err = common::client(&server).providers::<$provider>().$op($($arg),*).await.unwrap_err();
            assert!(err.is_not_found(), "{err:?}");
            assert!(matches!(&err, Error::NotFound { kind, id } if *kind == $kind && id == "5"), "{err:?}");
            assert_eq!(err.to_string(), concat!($kind, " 5 not found."));
            common::assert_query(&server, $verb, $route, $query);
            common::assert_count(&server, &method, $route, 1);
        }
    };
}

by_id!(
    movie_get,
    via movies().get,
    "GET",
    "/api/v3/movie/5",
    "Movie",
    [common::id(5)],
    &[]
);
by_id!(
    movie_update,
    via movies().update,
    "PUT",
    "/api/v3/movie/5",
    "Movie",
    [common::id(5), with_id(5), MoveFiles::No],
    &[("moveFiles", "false")]
);
by_id!(
    movie_delete,
    via movies().delete,
    "DELETE",
    "/api/v3/movie/5",
    "Movie",
    [common::id(5), DeleteFiles::Keep, AddImportExclusion::No],
    &[("deleteFiles", "false"), ("addImportExclusion", "false")]
);
by_id!(
    movie_file_get,
    via movie_files().get,
    "GET",
    "/api/v3/moviefile/5",
    "Movie file",
    [common::id(5)],
    &[]
);
by_id!(
    movie_file_delete,
    via movie_files().delete,
    "DELETE",
    "/api/v3/moviefile/5",
    "Movie file",
    [common::id(5)],
    &[]
);
by_id!(
    movie_file_update,
    via movie_files().update,
    "PUT",
    "/api/v3/moviefile/5",
    "Movie file",
    [common::id(5), with_id(5)],
    &[]
);
by_id!(
    collection_get,
    via collections().get,
    "GET",
    "/api/v3/collection/5",
    "Collection",
    [common::id(5)],
    &[]
);
by_id!(
    collection_update,
    via collections().update,
    "PUT",
    "/api/v3/collection/5",
    "Collection",
    [common::id(5), with_id(5)],
    &[]
);
by_id!(
    quality_profile_get,
    via quality_profiles().get,
    "GET",
    "/api/v3/qualityprofile/5",
    "Quality profile",
    [common::id(5)],
    &[]
);
by_id!(
    quality_profile_update,
    via quality_profiles().update,
    "PUT",
    "/api/v3/qualityprofile/5",
    "Quality profile",
    [common::id(5), with_id(5)],
    &[]
);
by_id!(
    quality_profile_delete,
    via quality_profiles().delete,
    "DELETE",
    "/api/v3/qualityprofile/5",
    "Quality profile",
    [common::id(5)],
    &[]
);
by_id!(
    quality_definition_get,
    via quality_definitions().get,
    "GET",
    "/api/v3/qualitydefinition/5",
    "Quality definition",
    [common::id(5)],
    &[]
);
by_id!(
    quality_definition_set,
    via quality_definitions().update,
    "PUT",
    "/api/v3/qualitydefinition/5",
    "Quality definition",
    [common::id(5), with_id(5)],
    &[]
);
by_id!(
    custom_format_get,
    via custom_formats().get,
    "GET",
    "/api/v3/customformat/5",
    "Custom format",
    [common::id(5)],
    &[]
);
by_id!(
    custom_format_update,
    via custom_formats().update,
    "PUT",
    "/api/v3/customformat/5",
    "Custom format",
    [common::id(5), with_id(5)],
    &[]
);
by_id!(
    custom_format_delete,
    via custom_formats().delete,
    "DELETE",
    "/api/v3/customformat/5",
    "Custom format",
    [common::id(5)],
    &[]
);
by_id!(
    delay_profile_get,
    via delay_profiles().get,
    "GET",
    "/api/v3/delayprofile/5",
    "Delay profile",
    [common::id(5)],
    &[]
);
by_id!(
    delay_profile_update,
    via delay_profiles().update,
    "PUT",
    "/api/v3/delayprofile/5",
    "Delay profile",
    [common::id(5), with_id(5)],
    &[]
);
by_id!(
    delay_profile_delete,
    via delay_profiles().delete,
    "DELETE",
    "/api/v3/delayprofile/5",
    "Delay profile",
    [common::id(5)],
    &[]
);
by_id!(
    delay_profile_reorder,
    via delay_profiles().reorder,
    "PUT",
    "/api/v3/delayprofile/reorder/5",
    "Delay profile",
    [common::id(5), None],
    &[]
);
by_id!(
    release_profile_get,
    via release_profiles().get,
    "GET",
    "/api/v3/releaseprofile/5",
    "Release profile",
    [common::id(5)],
    &[]
);
by_id!(
    release_profile_update,
    via release_profiles().update,
    "PUT",
    "/api/v3/releaseprofile/5",
    "Release profile",
    [common::id(5), with_id(5)],
    &[]
);
by_id!(
    release_profile_delete,
    via release_profiles().delete,
    "DELETE",
    "/api/v3/releaseprofile/5",
    "Release profile",
    [common::id(5)],
    &[]
);
by_id!(
    root_folder_get,
    via root_folders().get,
    "GET",
    "/api/v3/rootfolder/5",
    "Root folder",
    [common::id(5)],
    &[]
);
by_id!(
    root_folder_delete,
    via root_folders().delete,
    "DELETE",
    "/api/v3/rootfolder/5",
    "Root folder",
    [common::id(5)],
    &[]
);
by_id!(
    tag_get,
    via tags().get,
    "GET",
    "/api/v3/tag/5",
    "Tag",
    [common::id(5)],
    &[]
);
by_id!(
    tag_update,
    via tags().update,
    "PUT",
    "/api/v3/tag/5",
    "Tag",
    [common::id(5), models::TagResource::default()],
    &[]
);
by_id!(
    tag_delete,
    via tags().delete,
    "DELETE",
    "/api/v3/tag/5",
    "Tag",
    [common::id(5)],
    &[]
);
by_id!(
    tag_detail_get,
    via tags().detail,
    "GET",
    "/api/v3/tag/detail/5",
    "Tag",
    [common::id(5)],
    &[]
);
by_id!(
    auto_tagging_get,
    via auto_tagging().get,
    "GET",
    "/api/v3/autotagging/5",
    "Auto-tagging rule",
    [common::id(5)],
    &[]
);
by_id!(
    auto_tagging_update,
    via auto_tagging().update,
    "PUT",
    "/api/v3/autotagging/5",
    "Auto-tagging rule",
    [common::id(5), with_id(5)],
    &[]
);
by_id!(
    auto_tagging_delete,
    via auto_tagging().delete,
    "DELETE",
    "/api/v3/autotagging/5",
    "Auto-tagging rule",
    [common::id(5)],
    &[]
);
by_id!(
    queue_remove,
    via queue().delete,
    "DELETE",
    "/api/v3/queue/5",
    "Queue item",
    [common::id(5), QueueRemoval::default()],
    &[
        ("removeFromClient", "false"),
        ("blocklist", "false"),
        ("skipRedownload", "false")
    ]
);
by_id!(
    queue_grab,
    via queue().grab,
    "POST",
    "/api/v3/queue/grab/5",
    "Queue item",
    [common::id(5)],
    &[]
);
by_id!(
    history_retry,
    via history().retry,
    "POST",
    "/api/v3/history/failed/5",
    "History item",
    [common::id(5)],
    &[]
);
by_id!(
    blocklist_remove,
    via blocklist().delete,
    "DELETE",
    "/api/v3/blocklist/5",
    "Blocklist item",
    [common::id(5)],
    &[]
);
by_id!(command_get, via commands().get, "GET", "/api/v3/command/5", "Command", [common::id(5)], &[]);
by_id!(
    command_cancel,
    via commands().cancel,
    "DELETE",
    "/api/v3/command/5",
    "Command",
    [common::id(5)],
    &[]
);
by_id!(task_get, via system().task, "GET", "/api/v3/system/task/5", "Task", [common::id(5)], &[]);
by_id!(
    backup_delete,
    via backups().delete,
    "DELETE",
    "/api/v3/system/backup/5",
    "Backup",
    [common::id(5)],
    &[]
);
by_id!(
    backup_restore,
    via backups().restore,
    "POST",
    "/api/v3/system/backup/restore/5",
    "Backup",
    [common::id(5)],
    &[]
);
by_id!(indexer_get, via providers::<Indexer>().get, "GET", "/api/v3/indexer/5", "Indexer", [common::id(5)], &[]);
by_id!(
    indexer_update,
    via providers::<Indexer>().update,
    "PUT",
    "/api/v3/indexer/5",
    "Indexer",
    [with_id(5), radarr_core::providers::ForceSave::No],
    &[]
);
by_id!(
    indexer_delete,
    via providers::<Indexer>().delete,
    "DELETE",
    "/api/v3/indexer/5",
    "Indexer",
    [common::id(5)],
    &[]
);
by_id!(
    download_client_get,
    via providers::<DownloadClient>().get,
    "GET",
    "/api/v3/downloadclient/5",
    "Download client",
    [common::id(5)],
    &[]
);
by_id!(
    download_client_update,
    via providers::<DownloadClient>().update,
    "PUT",
    "/api/v3/downloadclient/5",
    "Download client",
    [with_id(5), radarr_core::providers::ForceSave::No],
    &[]
);
by_id!(
    download_client_delete,
    via providers::<DownloadClient>().delete,
    "DELETE",
    "/api/v3/downloadclient/5",
    "Download client",
    [common::id(5)],
    &[]
);
by_id!(
    notification_get,
    via providers::<Notification>().get,
    "GET",
    "/api/v3/notification/5",
    "Notification",
    [common::id(5)],
    &[]
);
by_id!(
    notification_update,
    via providers::<Notification>().update,
    "PUT",
    "/api/v3/notification/5",
    "Notification",
    [with_id(5), radarr_core::providers::ForceSave::No],
    &[]
);
by_id!(
    notification_delete,
    via providers::<Notification>().delete,
    "DELETE",
    "/api/v3/notification/5",
    "Notification",
    [common::id(5)],
    &[]
);
by_id!(
    import_list_get,
    via providers::<ImportList>().get,
    "GET",
    "/api/v3/importlist/5",
    "Import list",
    [common::id(5)],
    &[]
);
by_id!(
    import_list_update,
    via providers::<ImportList>().update,
    "PUT",
    "/api/v3/importlist/5",
    "Import list",
    [with_id(5), radarr_core::providers::ForceSave::No],
    &[]
);
by_id!(
    import_list_delete,
    via providers::<ImportList>().delete,
    "DELETE",
    "/api/v3/importlist/5",
    "Import list",
    [common::id(5)],
    &[]
);
by_id!(
    metadata_get,
    via providers::<Metadata>().get,
    "GET",
    "/api/v3/metadata/5",
    "Metadata consumer",
    [common::id(5)],
    &[]
);
by_id!(
    metadata_update,
    via providers::<Metadata>().update,
    "PUT",
    "/api/v3/metadata/5",
    "Metadata consumer",
    [with_id(5), radarr_core::providers::ForceSave::No],
    &[]
);
by_id!(
    metadata_delete,
    via providers::<Metadata>().delete,
    "DELETE",
    "/api/v3/metadata/5",
    "Metadata consumer",
    [common::id(5)],
    &[]
);
by_id!(
    exclusion_get,
    via exclusions().get,
    "GET",
    "/api/v3/exclusions/5",
    "Exclusion",
    [common::id(5)],
    &[]
);
by_id!(
    exclusion_update,
    via exclusions().update,
    "PUT",
    "/api/v3/exclusions/5",
    "Exclusion",
    [common::id(5), with_id(5)],
    &[]
);
by_id!(
    exclusion_delete,
    via exclusions().delete,
    "DELETE",
    "/api/v3/exclusions/5",
    "Exclusion",
    [common::id(5)],
    &[]
);
by_id!(
    remote_path_mapping_get,
    via remote_path_mappings().get,
    "GET",
    "/api/v3/remotepathmapping/5",
    "Remote path mapping",
    [common::id(5)],
    &[]
);
by_id!(
    remote_path_mapping_update,
    via remote_path_mappings().update,
    "PUT",
    "/api/v3/remotepathmapping/5",
    "Remote path mapping",
    [common::id(5), with_id(99)],
    &[]
);
by_id!(
    remote_path_mapping_delete,
    via remote_path_mappings().delete,
    "DELETE",
    "/api/v3/remotepathmapping/5",
    "Remote path mapping",
    [common::id(5)],
    &[]
);

#[tokio::test]
async fn excluded_requests_keep_api_404() {
    let server = InMemory::new();
    server.respond(Method::GET, "/api/v3/history/movie", Canned::status(404));
    server.respond(Method::PUT, "/api/v3/config/host/1", Canned::status(404));
    server.respond(Method::GET, "/api/v3/tag/5", Canned::status(404));
    let client = common::client(&server);
    let errors = [
        client
            .history()
            .for_movie(
                common::id(5),
                MovieHistoryQuery {
                    include_movie: Some(true),
                    ..MovieHistoryQuery::default()
                },
            )
            .await
            .unwrap_err(),
        client
            .config()
            .set::<radarr_core::client::config::Host>(with_id(1))
            .await
            .unwrap_err(),
        client
            .request(Method::GET, ["api", "v3", "tag", "5"])
            .send_empty()
            .await
            .unwrap_err(),
    ];
    for error in errors {
        assert!(error.is_not_found());
        assert!(
            matches!(error, Error::Api(ref api) if api.status() == 404),
            "{error:?}"
        );
    }
    common::assert_query(
        &server,
        "GET",
        "/api/v3/history/movie",
        &[("movieId", "5"), ("includeMovie", "true")],
    );
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    common::assert_query(&server, "GET", "/api/v3/tag/5", &[]);
    common::assert_count(&server, &Method::GET, "/api/v3/history/movie", 1);
    common::assert_count(&server, &Method::PUT, "/api/v3/config/host/1", 1);
    common::assert_count(&server, &Method::GET, "/api/v3/tag/5", 1);
}

#[tokio::test]
async fn by_id_500_stays_api() {
    let server = InMemory::new();
    server.respond(Method::GET, "/api/v3/tag/5", Canned::status(500));
    let error = common::client(&server)
        .tags()
        .get(common::id(5))
        .await
        .unwrap_err();
    assert!(!error.is_not_found());
    assert!(matches!(error, Error::Api(ref api) if api.status() == 500));
    common::assert_count(&server, &Method::GET, "/api/v3/tag/5", 1);
}

fn assert_decode(error: &Error, expected_endpoint: &str) {
    assert!(
        matches!(error, Error::Deserialization { endpoint, .. } if *endpoint == expected_endpoint),
        "{error:?}"
    );
    assert!(
        std::error::Error::source(error)
            .and_then(|source| source.downcast_ref::<radarr_core::error::DeserializationError>())
            .is_some()
    );
    assert_eq!(
        error.to_string(),
        format!("could not decode the response from {expected_endpoint}")
    );
}

#[tokio::test]
async fn by_id_decode_names_the_route_and_keeps_the_source() {
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/tag/5",
        Canned::status(200).text("not json"),
    );
    assert_decode(
        &common::client(&server)
            .tags()
            .get(common::id(5))
            .await
            .unwrap_err(),
        "/api/v3/tag/{id}",
    );
    common::assert_count(&server, &Method::GET, "/api/v3/tag/5", 1);
}

#[tokio::test]
async fn raw_request_decode_is_labelled_raw_request() {
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/tag/5",
        Canned::status(200).text("not json"),
    );
    let error = common::client(&server)
        .request(Method::GET, ["api", "v3", "tag"])
        .segment(5)
        .query("test", "value")
        .send::<serde_json::Value>()
        .await
        .unwrap_err();
    assert_decode(&error, "raw request");
    common::assert_query(&server, "GET", "/api/v3/tag/5", &[("test", "value")]);
    common::assert_count(&server, &Method::GET, "/api/v3/tag/5", 1);
}

#[tokio::test]
async fn provider_test_decode_names_the_route_and_keeps_the_source() {
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/indexer/5",
        Canned::status(200).with_json(&json!({"id": 5})),
    );
    server.respond(
        Method::POST,
        "/api/v3/indexer/test",
        Canned::status(400).with_json(&json!({"message": "not an array"})),
    );
    assert_decode(
        &common::client(&server)
            .providers::<Indexer>()
            .test(common::id(5))
            .await
            .unwrap_err(),
        "/api/v3/indexer/test",
    );
    common::assert_count(&server, &Method::GET, "/api/v3/indexer/5", 1);
    common::assert_count(&server, &Method::POST, "/api/v3/indexer/test", 1);
}

by_id!(
    indexer_test,
    via providers::<Indexer>().test,
    "GET",
    "/api/v3/indexer/5",
    "Indexer",
    [common::id(5)],
    &[]
);
by_id!(
    download_client_test,
    via providers::<DownloadClient>().test,
    "GET",
    "/api/v3/downloadclient/5",
    "Download client",
    [common::id(5)],
    &[]
);
by_id!(
    notification_test,
    via providers::<Notification>().test,
    "GET",
    "/api/v3/notification/5",
    "Notification",
    [common::id(5)],
    &[]
);
by_id!(
    import_list_test,
    via providers::<ImportList>().test,
    "GET",
    "/api/v3/importlist/5",
    "Import list",
    [common::id(5)],
    &[]
);
by_id!(
    metadata_test,
    via providers::<Metadata>().test,
    "GET",
    "/api/v3/metadata/5",
    "Metadata consumer",
    [common::id(5)],
    &[]
);
