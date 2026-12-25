//! The catalogue's routes table.
//!
//! [`ROUTES`] lists every `(method, route template)` a catalogue operation
//! sends; the request table checks each row's requests against it.

use std::collections::BTreeSet;

use radarr_catalog::names;

use crate::request_table::{SentRoutes, sent_routes};

/// Every `(method, route)` a catalogue operation sends, with
/// the operations that reach it. A route template's `{id}` or `{filename}`
/// is any value; each provider kind and configuration section has its own
/// rows.
const ROUTES: &[(&str, &str, &[&str])] = &[
    ("GET", "/api/v3/movie", &["list_movies"]),
    (
        "GET",
        "/api/v3/movie/{id}",
        &["get_movie", "set_movie_monitored"],
    ),
    ("GET", "/api/v3/movie/lookup", &["lookup_movie"]),
    ("GET", "/api/v3/movie/lookup/tmdb", &["add_movie"]),
    ("POST", "/api/v3/movie", &["add_movie"]),
    (
        "PUT",
        "/api/v3/movie/{id}",
        &["update_movie", "set_movie_monitored"],
    ),
    ("DELETE", "/api/v3/movie/{id}", &["delete_movie"]),
    ("PUT", "/api/v3/movie/editor", &["bulk_edit_movies"]),
    ("DELETE", "/api/v3/movie/editor", &["bulk_delete_movies"]),
    ("GET", "/api/v3/rename", &["preview_movie_rename"]),
    (
        "GET",
        "/api/v3/alttitle",
        &["list_movie_alternative_titles"],
    ),
    ("GET", "/api/v3/extrafile", &["list_movie_extra_files"]),
    ("GET", "/api/v3/credit", &["list_movie_credits"]),
    ("POST", "/api/v3/movie/import", &["import_movies"]),
    (
        "GET",
        "/api/v3/moviefile",
        &["list_movie_files", "bulk_delete_movie_files"],
    ),
    ("GET", "/api/v3/moviefile/{id}", &["get_movie_file"]),
    ("PUT", "/api/v3/moviefile/{id}", &["update_movie_file"]),
    ("PUT", "/api/v3/moviefile/bulk", &["bulk_edit_movie_files"]),
    ("DELETE", "/api/v3/moviefile/{id}", &["delete_movie_file"]),
    (
        "DELETE",
        "/api/v3/moviefile/bulk",
        &["bulk_delete_movie_files"],
    ),
    ("GET", "/api/v3/collection", &["list_collections"]),
    ("GET", "/api/v3/collection/{id}", &["get_collection"]),
    ("PUT", "/api/v3/collection/{id}", &["update_collection"]),
    ("PUT", "/api/v3/collection", &["bulk_edit_collections"]),
    ("GET", "/api/v3/queue", &["list_queue"]),
    ("GET", "/api/v3/queue/status", &["get_queue_status"]),
    ("DELETE", "/api/v3/queue/{id}", &["remove_queue_items"]),
    ("DELETE", "/api/v3/queue/bulk", &["remove_queue_items"]),
    ("POST", "/api/v3/queue/grab/{id}", &["grab_queue_items"]),
    ("POST", "/api/v3/queue/grab/bulk", &["grab_queue_items"]),
    ("GET", "/api/v3/history", &["list_history"]),
    ("GET", "/api/v3/history/movie", &["list_history"]),
    (
        "POST",
        "/api/v3/history/failed/{id}",
        &["retry_history_item"],
    ),
    (
        "GET",
        "/api/v3/blocklist",
        &["list_blocklist", "clear_blocklist"],
    ),
    ("GET", "/api/v3/blocklist/movie", &["list_blocklist"]),
    (
        "DELETE",
        "/api/v3/blocklist/{id}",
        &["remove_blocklist_item"],
    ),
    ("DELETE", "/api/v3/blocklist/bulk", &["clear_blocklist"]),
    ("GET", "/api/v3/wanted/missing", &["list_wanted_missing"]),
    ("GET", "/api/v3/wanted/cutoff", &["list_wanted_cutoff"]),
    ("GET", "/api/v3/calendar", &["list_calendar"]),
    ("GET", "/api/v3/release", &["search_releases"]),
    ("POST", "/api/v3/release", &["grab_release"]),
    ("GET", "/api/v3/parse", &["parse_title"]),
    ("GET", "/api/v3/manualimport", &["list_manual_import"]),
    ("POST", "/api/v3/manualimport", &["reprocess_manual_import"]),
    ("GET", "/api/v3/tag", &["list_tags"]),
    ("GET", "/api/v3/tag/{id}", &["get_tag"]),
    ("POST", "/api/v3/tag", &["create_tag"]),
    ("PUT", "/api/v3/tag/{id}", &["update_tag"]),
    ("DELETE", "/api/v3/tag/{id}", &["delete_tag"]),
    ("GET", "/api/v3/tag/detail", &["list_tag_details"]),
    ("GET", "/api/v3/tag/detail/{id}", &["get_tag_details"]),
    ("GET", "/api/v3/autotagging", &["list_auto_tagging"]),
    ("GET", "/api/v3/autotagging/{id}", &["get_auto_tagging"]),
    ("POST", "/api/v3/autotagging", &["create_auto_tagging"]),
    ("PUT", "/api/v3/autotagging/{id}", &["update_auto_tagging"]),
    (
        "DELETE",
        "/api/v3/autotagging/{id}",
        &["delete_auto_tagging"],
    ),
    (
        "GET",
        "/api/v3/autotagging/schema",
        &["get_auto_tagging_schema"],
    ),
    ("GET", "/api/v3/qualityprofile", &["list_quality_profiles"]),
    (
        "GET",
        "/api/v3/qualityprofile/{id}",
        &["get_quality_profile"],
    ),
    (
        "POST",
        "/api/v3/qualityprofile",
        &["create_quality_profile"],
    ),
    (
        "PUT",
        "/api/v3/qualityprofile/{id}",
        &["update_quality_profile"],
    ),
    (
        "DELETE",
        "/api/v3/qualityprofile/{id}",
        &["delete_quality_profile"],
    ),
    (
        "GET",
        "/api/v3/qualityprofile/schema",
        &["get_quality_profile_schema"],
    ),
    ("GET", "/api/v3/customformat", &["list_custom_formats"]),
    ("GET", "/api/v3/customformat/{id}", &["get_custom_format"]),
    ("POST", "/api/v3/customformat", &["create_custom_format"]),
    (
        "PUT",
        "/api/v3/customformat/{id}",
        &["update_custom_format"],
    ),
    (
        "DELETE",
        "/api/v3/customformat/{id}",
        &["delete_custom_format"],
    ),
    (
        "GET",
        "/api/v3/customformat/schema",
        &["get_custom_format_schema"],
    ),
    (
        "PUT",
        "/api/v3/customformat/bulk",
        &["bulk_edit_custom_formats"],
    ),
    (
        "DELETE",
        "/api/v3/customformat/bulk",
        &["bulk_delete_custom_formats"],
    ),
    ("GET", "/api/v3/delayprofile", &["list_delay_profiles"]),
    ("GET", "/api/v3/delayprofile/{id}", &["get_delay_profile"]),
    ("POST", "/api/v3/delayprofile", &["create_delay_profile"]),
    (
        "PUT",
        "/api/v3/delayprofile/{id}",
        &["update_delay_profile"],
    ),
    (
        "DELETE",
        "/api/v3/delayprofile/{id}",
        &["delete_delay_profile"],
    ),
    (
        "PUT",
        "/api/v3/delayprofile/reorder/{id}",
        &["reorder_delay_profile"],
    ),
    ("GET", "/api/v3/releaseprofile", &["list_release_profiles"]),
    (
        "GET",
        "/api/v3/releaseprofile/{id}",
        &["get_release_profile"],
    ),
    (
        "POST",
        "/api/v3/releaseprofile",
        &["create_release_profile"],
    ),
    (
        "PUT",
        "/api/v3/releaseprofile/{id}",
        &["update_release_profile"],
    ),
    (
        "DELETE",
        "/api/v3/releaseprofile/{id}",
        &["delete_release_profile"],
    ),
    (
        "GET",
        "/api/v3/qualitydefinition",
        &["list_quality_definitions"],
    ),
    (
        "GET",
        "/api/v3/qualitydefinition/{id}",
        &["get_quality_definition"],
    ),
    (
        "GET",
        "/api/v3/qualitydefinition/limits",
        &["get_quality_definition_limits"],
    ),
    (
        "PUT",
        "/api/v3/qualitydefinition/{id}",
        &["update_quality_definition"],
    ),
    (
        "PUT",
        "/api/v3/qualitydefinition/update",
        &["bulk_update_quality_definitions"],
    ),
    ("GET", "/api/v3/language", &["list_languages"]),
    ("GET", "/api/v3/indexerflag", &["list_indexer_flags"]),
    (
        "GET",
        "/api/v3/indexer",
        &[
            "list_indexers",
            "list_providers",
            "test_all_indexers",
            "test_all_providers",
        ],
    ),
    (
        "GET",
        "/api/v3/indexer/{id}",
        &[
            "get_indexer",
            "get_provider",
            "test_indexer",
            "test_provider",
        ],
    ),
    (
        "GET",
        "/api/v3/indexer/schema",
        &["get_indexer_schema", "get_provider_schema"],
    ),
    (
        "POST",
        "/api/v3/indexer",
        &["create_indexer", "create_provider"],
    ),
    (
        "PUT",
        "/api/v3/indexer/{id}",
        &["update_indexer", "update_provider"],
    ),
    (
        "DELETE",
        "/api/v3/indexer/{id}",
        &["delete_indexer", "delete_provider"],
    ),
    (
        "POST",
        "/api/v3/indexer/test",
        &["test_indexer", "test_provider"],
    ),
    (
        "POST",
        "/api/v3/indexer/testall",
        &["test_all_indexers", "test_all_providers"],
    ),
    (
        "PUT",
        "/api/v3/indexer/bulk",
        &["bulk_edit_indexers", "bulk_edit_providers"],
    ),
    (
        "DELETE",
        "/api/v3/indexer/bulk",
        &["bulk_delete_indexers", "bulk_delete_providers"],
    ),
    (
        "GET",
        "/api/v3/downloadclient",
        &[
            "list_download_clients",
            "list_providers",
            "test_all_download_clients",
            "test_all_providers",
        ],
    ),
    (
        "GET",
        "/api/v3/downloadclient/{id}",
        &[
            "get_download_client",
            "get_provider",
            "test_download_client",
            "test_provider",
        ],
    ),
    (
        "GET",
        "/api/v3/downloadclient/schema",
        &["get_download_client_schema", "get_provider_schema"],
    ),
    (
        "POST",
        "/api/v3/downloadclient",
        &["create_download_client", "create_provider"],
    ),
    (
        "PUT",
        "/api/v3/downloadclient/{id}",
        &["update_download_client", "update_provider"],
    ),
    (
        "DELETE",
        "/api/v3/downloadclient/{id}",
        &["delete_download_client", "delete_provider"],
    ),
    (
        "POST",
        "/api/v3/downloadclient/test",
        &["test_download_client", "test_provider"],
    ),
    (
        "POST",
        "/api/v3/downloadclient/testall",
        &["test_all_download_clients", "test_all_providers"],
    ),
    (
        "PUT",
        "/api/v3/downloadclient/bulk",
        &["bulk_edit_download_clients", "bulk_edit_providers"],
    ),
    (
        "DELETE",
        "/api/v3/downloadclient/bulk",
        &["bulk_delete_download_clients", "bulk_delete_providers"],
    ),
    (
        "GET",
        "/api/v3/importlist",
        &[
            "list_import_lists",
            "list_providers",
            "test_all_import_lists",
            "test_all_providers",
        ],
    ),
    (
        "GET",
        "/api/v3/importlist/{id}",
        &[
            "get_import_list",
            "get_provider",
            "test_import_list",
            "test_provider",
        ],
    ),
    (
        "GET",
        "/api/v3/importlist/schema",
        &["get_import_list_schema", "get_provider_schema"],
    ),
    (
        "POST",
        "/api/v3/importlist",
        &["create_import_list", "create_provider"],
    ),
    (
        "PUT",
        "/api/v3/importlist/{id}",
        &["update_import_list", "update_provider"],
    ),
    (
        "DELETE",
        "/api/v3/importlist/{id}",
        &["delete_import_list", "delete_provider"],
    ),
    (
        "POST",
        "/api/v3/importlist/test",
        &["test_import_list", "test_provider"],
    ),
    (
        "POST",
        "/api/v3/importlist/testall",
        &["test_all_import_lists", "test_all_providers"],
    ),
    (
        "PUT",
        "/api/v3/importlist/bulk",
        &["bulk_edit_import_lists", "bulk_edit_providers"],
    ),
    (
        "DELETE",
        "/api/v3/importlist/bulk",
        &["bulk_delete_import_lists", "bulk_delete_providers"],
    ),
    (
        "GET",
        "/api/v3/notification",
        &[
            "list_notifications",
            "list_providers",
            "test_all_notifications",
            "test_all_providers",
        ],
    ),
    (
        "GET",
        "/api/v3/notification/{id}",
        &[
            "get_notification",
            "get_provider",
            "test_notification",
            "test_provider",
        ],
    ),
    (
        "GET",
        "/api/v3/notification/schema",
        &["get_notification_schema", "get_provider_schema"],
    ),
    (
        "POST",
        "/api/v3/notification",
        &["create_notification", "create_provider"],
    ),
    (
        "PUT",
        "/api/v3/notification/{id}",
        &["update_notification", "update_provider"],
    ),
    (
        "DELETE",
        "/api/v3/notification/{id}",
        &["delete_notification", "delete_provider"],
    ),
    (
        "POST",
        "/api/v3/notification/test",
        &["test_notification", "test_provider"],
    ),
    (
        "POST",
        "/api/v3/notification/testall",
        &["test_all_notifications", "test_all_providers"],
    ),
    (
        "GET",
        "/api/v3/metadata",
        &[
            "list_metadata_consumers",
            "list_providers",
            "test_all_metadata_consumers",
            "test_all_providers",
        ],
    ),
    (
        "GET",
        "/api/v3/metadata/{id}",
        &[
            "get_metadata_consumer",
            "get_provider",
            "test_metadata_consumer",
            "test_provider",
        ],
    ),
    (
        "GET",
        "/api/v3/metadata/schema",
        &["get_metadata_consumer_schema", "get_provider_schema"],
    ),
    (
        "POST",
        "/api/v3/metadata",
        &["create_metadata_consumer", "create_provider"],
    ),
    (
        "PUT",
        "/api/v3/metadata/{id}",
        &["update_metadata_consumer", "update_provider"],
    ),
    (
        "DELETE",
        "/api/v3/metadata/{id}",
        &["delete_metadata_consumer", "delete_provider"],
    ),
    (
        "POST",
        "/api/v3/metadata/test",
        &["test_metadata_consumer", "test_provider"],
    ),
    (
        "POST",
        "/api/v3/metadata/testall",
        &["test_all_metadata_consumers", "test_all_providers"],
    ),
    (
        "GET",
        "/api/v3/config/naming",
        &["get_naming_config", "get_config"],
    ),
    (
        "PUT",
        "/api/v3/config/naming/{id}",
        &["set_naming_config", "set_config"],
    ),
    (
        "GET",
        "/api/v3/config/mediamanagement",
        &["get_media_management_config", "get_config"],
    ),
    (
        "PUT",
        "/api/v3/config/mediamanagement/{id}",
        &["set_media_management_config", "set_config"],
    ),
    (
        "GET",
        "/api/v3/config/indexer",
        &["get_indexer_config", "get_config"],
    ),
    (
        "PUT",
        "/api/v3/config/indexer/{id}",
        &["set_indexer_config", "set_config"],
    ),
    (
        "GET",
        "/api/v3/config/downloadclient",
        &["get_download_client_config", "get_config"],
    ),
    (
        "PUT",
        "/api/v3/config/downloadclient/{id}",
        &["set_download_client_config", "set_config"],
    ),
    (
        "GET",
        "/api/v3/config/importlist",
        &["get_import_list_config", "get_config"],
    ),
    (
        "PUT",
        "/api/v3/config/importlist/{id}",
        &["set_import_list_config", "set_config"],
    ),
    (
        "GET",
        "/api/v3/config/metadata",
        &["get_metadata_config", "get_config"],
    ),
    (
        "PUT",
        "/api/v3/config/metadata/{id}",
        &["set_metadata_config", "set_config"],
    ),
    (
        "GET",
        "/api/v3/config/host",
        &["get_host_config", "get_config"],
    ),
    ("PUT", "/api/v3/config/host/{id}", &["set_host_config"]),
    ("GET", "/api/v3/config/ui", &["get_ui_config", "get_config"]),
    (
        "PUT",
        "/api/v3/config/ui/{id}",
        &["set_ui_config", "set_config"],
    ),
    (
        "GET",
        "/api/v3/config/naming/examples",
        &["get_naming_config_examples"],
    ),
    ("GET", "/api/v3/exclusions", &["list_exclusions"]),
    ("GET", "/api/v3/exclusions/paged", &["list_exclusions"]),
    ("GET", "/api/v3/exclusions/{id}", &["get_exclusion"]),
    ("POST", "/api/v3/exclusions", &["create_exclusion"]),
    ("PUT", "/api/v3/exclusions/{id}", &["update_exclusion"]),
    ("DELETE", "/api/v3/exclusions/{id}", &["delete_exclusion"]),
    (
        "POST",
        "/api/v3/exclusions/bulk",
        &["bulk_create_exclusions"],
    ),
    (
        "DELETE",
        "/api/v3/exclusions/bulk",
        &["bulk_delete_exclusions"],
    ),
    (
        "GET",
        "/api/v3/importlist/movie",
        &["list_import_list_movies"],
    ),
    (
        "POST",
        "/api/v3/importlist/movie",
        &["create_import_list_movies"],
    ),
    ("GET", "/api/v3/rootfolder", &["list_root_folders"]),
    ("GET", "/api/v3/rootfolder/{id}", &["get_root_folder"]),
    ("POST", "/api/v3/rootfolder", &["create_root_folder"]),
    ("DELETE", "/api/v3/rootfolder/{id}", &["delete_root_folder"]),
    (
        "GET",
        "/api/v3/remotepathmapping",
        &["list_remote_path_mappings"],
    ),
    (
        "GET",
        "/api/v3/remotepathmapping/{id}",
        &["get_remote_path_mapping"],
    ),
    (
        "POST",
        "/api/v3/remotepathmapping",
        &["create_remote_path_mapping"],
    ),
    (
        "PUT",
        "/api/v3/remotepathmapping/{id}",
        &["update_remote_path_mapping"],
    ),
    (
        "DELETE",
        "/api/v3/remotepathmapping/{id}",
        &["delete_remote_path_mapping"],
    ),
    ("GET", "/api/v3/filesystem", &["browse_filesystem"]),
    ("GET", "/api/v3/filesystem/type", &["get_filesystem_type"]),
    (
        "GET",
        "/api/v3/filesystem/mediafiles",
        &["list_filesystem_media_files"],
    ),
    ("GET", "/api/v3/system/status", &["get_system_status"]),
    ("GET", "/api/v3/health", &["list_health_checks"]),
    ("GET", "/api/v3/diskspace", &["list_disk_space"]),
    ("GET", "/ping", &["ping_server"]),
    ("GET", "/api", &["get_api_info"]),
    ("GET", "/api/v3/system/task", &["list_tasks"]),
    ("GET", "/api/v3/system/task/{id}", &["get_task"]),
    ("POST", "/api/v3/system/restart", &["restart_server"]),
    ("POST", "/api/v3/system/shutdown", &["shutdown_server"]),
    ("GET", "/api/v3/update", &["list_updates"]),
    ("GET", "/api/v3/command", &["list_commands"]),
    ("GET", "/api/v3/command/{id}", &["get_command"]),
    ("DELETE", "/api/v3/command/{id}", &["cancel_command"]),
    (
        "POST",
        "/api/v3/command",
        &[
            "search_movie",
            "search_missing",
            "search_cutoff_unmet",
            "refresh_movie",
            "rescan_movie",
            "rename_files",
            "sync_rss",
            "run_command",
            "commit_manual_import",
        ],
    ),
    ("GET", "/api/v3/system/backup", &["list_backups"]),
    ("DELETE", "/api/v3/system/backup/{id}", &["delete_backup"]),
    (
        "POST",
        "/api/v3/system/backup/restore/{id}",
        &["restore_backup"],
    ),
    (
        "POST",
        "/api/v3/system/backup/restore/upload",
        &["restore_backup_archive"],
    ),
    ("GET", "/api/v3/log", &["list_logs"]),
    (
        "GET",
        "/api/v3/log/file",
        &["list_log_files", "get_log_file"],
    ),
    ("GET", "/api/v3/log/file/{filename}", &["get_log_file"]),
    (
        "GET",
        "/api/v3/log/file/update",
        &["list_log_files", "get_log_file"],
    ),
    (
        "GET",
        "/api/v3/log/file/update/{filename}",
        &["get_log_file"],
    ),
];

/// Asserts that `operation` may send `method route`: the route has a row in
/// [`ROUTES`] that names the operation.
#[track_caller]
pub(crate) fn assert_reaches(operation: &str, method: &str, route: &str) {
    let row = ROUTES
        .iter()
        .find(|(listed, template, _)| *listed == method && *template == route);
    assert!(
        row.is_some_and(|(_, _, operations)| operations.contains(&operation)),
        "{operation} sent {method} {route}, which has no route row naming it"
    );
}

#[tokio::test]
async fn every_operation_in_a_route_row_sends_that_route() {
    let listed: SentRoutes = ROUTES
        .iter()
        .flat_map(|(method, route, operations)| {
            operations
                .iter()
                .map(|operation| ((*method).to_owned(), (*route).to_owned(), *operation))
        })
        .collect();
    let sent = sent_routes().await;
    let stale: Vec<_> = listed.difference(&sent).collect();
    assert!(stale.is_empty(), "rows no operation sends: {stale:#?}");
    let unlisted: Vec<_> = sent.difference(&listed).collect();
    assert!(unlisted.is_empty(), "routes with no row: {unlisted:#?}");
}

#[test]
fn the_route_count_is_pinned() {
    assert_eq!(ROUTES.len(), 198, "covered routes");
}

#[test]
fn every_route_row_names_an_operation() {
    let declared: BTreeSet<&str> = names().collect();
    for (method, route, operations) in ROUTES {
        assert!(
            !operations.is_empty(),
            "{method} {route} names no operation"
        );
        for operation in *operations {
            assert!(
                declared.contains(operation),
                "{method} {route}: no operation {operation}"
            );
        }
    }
}

#[test]
fn every_operation_reaches_a_route_in_the_table() {
    let reaching: BTreeSet<&str> = ROUTES
        .iter()
        .flat_map(|(_, _, operations)| operations.iter().copied())
        .collect();
    for name in names() {
        assert!(reaching.contains(name), "{name} is in no route row");
    }
}

#[test]
fn the_route_table_lists_each_route_once() {
    let mut routes = BTreeSet::new();
    for (method, route, _) in ROUTES {
        assert!(
            routes.insert((method, route)),
            "{method} {route} is listed twice"
        );
    }
}
