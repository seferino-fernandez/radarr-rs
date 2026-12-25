//! One body test per tool, and the table that proves every advertised tool
//! has one: each test calls its tool over MCP against an in-memory Radarr
//! answering the routes the tool reads, and checks the tool succeeds after
//! sending exactly the listed requests.

use std::collections::BTreeSet;

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use super::catalog::Catalog;
use super::connection::{McpConnection, text as result_text};
use super::test_support::Radarr;

/// A 200 with an empty JSON object.
fn object() -> Canned {
    Canned::json(&json!({}))
}

/// A 200 with an empty JSON array.
fn list() -> Canned {
    Canned::json(&json!([]))
}

/// A 200 with the plain-text body `body`.
fn text(body: &str) -> Canned {
    Canned::ok().text(body)
}

/// Calls tool `name` with `arguments` against replies queued per method and
/// route template, and asserts it succeeds after sending `expected`, each
/// request as `METHOD path?query`.
async fn check(
    name: &str,
    arguments: Value,
    replies: Vec<(&str, &str, Canned)>,
    expected: &[&str],
) {
    let server = Radarr::new();
    for (method, route, reply) in replies {
        let method: Method = method.parse().expect("an HTTP method");
        server.respond(method, route, reply);
    }
    let response = McpConnection::open(&server)
        .await
        .call(name, &arguments)
        .await;
    let sent: Vec<String> = server
        .requests()
        .iter()
        .map(|request| {
            let query: Vec<String> = request
                .query()
                .iter()
                .map(|(key, value)| format!("{key}={value}"))
                .collect();
            if query.is_empty() {
                format!("{} {}", request.method(), request.path())
            } else {
                format!(
                    "{} {}?{}",
                    request.method(),
                    request.path(),
                    query.join("&")
                )
            }
        })
        .collect();
    assert_eq!(sent, expected, "{name} sent other requests: {response}");
    assert!(response.get("error").is_none(), "{name}: {response}");
    assert_ne!(
        response["result"]["isError"],
        true,
        "{name}: {}",
        result_text(&response)
    );
    assert!(
        response["result"]["structuredContent"].is_object(),
        "{name}: {response}"
    );
}

/// Declares one test per row, named after the tool it calls, and [`ROWS`],
/// the tools the rows call.
macro_rules! body_tests {
    ($(
        $tool:ident $arguments:tt
            replies [$($method:ident $route:literal => $reply:expr),* $(,)?]
            sends [$($sent:literal),* $(,)?];
    )*) => {
        /// The tool each body test calls.
        const ROWS: &[&str] = &[$(stringify!($tool)),*];

        $(
            #[tokio::test]
            async fn $tool() {
                check(
                    stringify!($tool),
                    json!($arguments),
                    vec![$((stringify!($method), $route, $reply)),*],
                    &[$($sent),*],
                )
                .await;
            }
        )*
    };
}

#[test]
fn every_advertised_tool_has_a_body_test() {
    let catalog = Catalog::new();
    let tools: BTreeSet<&str> = catalog.entries.keys().copied().collect();
    let rows: BTreeSet<&str> = ROWS.iter().copied().collect();
    let missing: Vec<String> = tools
        .difference(&rows)
        .map(|tool| format!("{tool}: no body test"))
        .collect();
    let unknown: Vec<String> = rows
        .difference(&tools)
        .map(|row| format!("{row}: a body test for no advertised tool"))
        .collect();
    assert_eq!(missing, [] as [String; 0]);
    assert_eq!(unknown, [] as [String; 0]);
    assert_eq!(rows.len(), ROWS.len(), "a tool has two body tests");
}

body_tests! {
    radarr_add_movie {"quality_profile_id": 1, "root_folder_path": "x", "tmdb_id": 1}
        replies [GET "/api/v3/movie/lookup/tmdb" => object(), POST "/api/v3/movie" => object()]
        sends ["GET /api/v3/movie/lookup/tmdb?tmdbId=1", "POST /api/v3/movie"];
    radarr_browse_filesystem {}
        replies [GET "/api/v3/filesystem" => object()]
        sends ["GET /api/v3/filesystem"];
    radarr_bulk_create_exclusions {"resource": [{"movieTitle": "The Matrix", "movieYear": 1999, "tmdbId": 603}]}
        replies [POST "/api/v3/exclusions/bulk" => list()]
        sends ["POST /api/v3/exclusions/bulk"];
    radarr_bulk_delete_custom_formats {"ids": [1]}
        replies [DELETE "/api/v3/customformat/bulk" => object()]
        sends ["DELETE /api/v3/customformat/bulk"];
    radarr_bulk_delete_exclusions {"ids": [1]}
        replies [DELETE "/api/v3/exclusions/bulk" => object()]
        sends ["DELETE /api/v3/exclusions/bulk"];
    radarr_bulk_delete_movie_files {"ids": [1]}
        replies [GET "/api/v3/moviefile" => list(), DELETE "/api/v3/moviefile/bulk" => object()]
        sends ["GET /api/v3/moviefile?movieFileIds=1", "DELETE /api/v3/moviefile/bulk"];
    radarr_bulk_delete_movies {"ids": [1]}
        replies [DELETE "/api/v3/movie/editor" => object()]
        sends ["DELETE /api/v3/movie/editor"];
    radarr_bulk_delete_providers {"ids": [1], "kind": "indexer"}
        replies [DELETE "/api/v3/indexer/bulk" => object()]
        sends ["DELETE /api/v3/indexer/bulk"];
    radarr_bulk_edit_collections {"ids": [1], "monitored": true}
        replies [PUT "/api/v3/collection" => list()]
        sends ["PUT /api/v3/collection"];
    radarr_bulk_edit_custom_formats {"ids": [1], "include_custom_format_when_renaming": false}
        replies [PUT "/api/v3/customformat/bulk" => list()]
        sends ["PUT /api/v3/customformat/bulk"];
    radarr_bulk_edit_movie_files {"resource": [{"id": 1}]}
        replies [PUT "/api/v3/moviefile/bulk" => list()]
        sends ["PUT /api/v3/moviefile/bulk"];
    radarr_bulk_edit_movies {"ids": [1], "monitored": true}
        replies [PUT "/api/v3/movie/editor" => list()]
        sends ["PUT /api/v3/movie/editor"];
    radarr_bulk_edit_providers {"enable_rss": false, "ids": [1], "kind": "indexer"}
        replies [PUT "/api/v3/indexer/bulk" => list()]
        sends ["PUT /api/v3/indexer/bulk"];
    radarr_bulk_update_quality_definitions {"resource": [{"id": 1}]}
        replies [PUT "/api/v3/qualitydefinition/update" => list()]
        sends ["PUT /api/v3/qualitydefinition/update"];
    radarr_cancel_command {"id": 1}
        replies [DELETE "/api/v3/command/{id}" => object()]
        sends ["DELETE /api/v3/command/1"];
    radarr_clear_blocklist {}
        replies [GET "/api/v3/blocklist" => object()]
        sends ["GET /api/v3/blocklist?page=1&pageSize=250"];
    radarr_commit_manual_import {"files": [{"movieId": 1, "path": "/downloads/x.mkv"}], "import_mode": "auto"}
        replies [POST "/api/v3/command" => object()]
        sends ["POST /api/v3/command"];
    radarr_create_auto_tagging {"resource": {}}
        replies [POST "/api/v3/autotagging" => object()]
        sends ["POST /api/v3/autotagging"];
    radarr_create_custom_format {"resource": {}}
        replies [POST "/api/v3/customformat" => object()]
        sends ["POST /api/v3/customformat"];
    radarr_create_delay_profile {"resource": {}}
        replies [POST "/api/v3/delayprofile" => object()]
        sends ["POST /api/v3/delayprofile"];
    radarr_create_exclusion {"resource": {}}
        replies [POST "/api/v3/exclusions" => object()]
        sends ["POST /api/v3/exclusions"];
    radarr_create_import_list_movies {"movies": [{"tmdbId": 603}]}
        replies [POST "/api/v3/importlist/movie" => list()]
        sends ["POST /api/v3/importlist/movie"];
    radarr_create_provider {"kind": "indexer", "resource": {}}
        replies [POST "/api/v3/indexer" => object()]
        sends ["POST /api/v3/indexer"];
    radarr_create_quality_profile {"resource": {}}
        replies [POST "/api/v3/qualityprofile" => object()]
        sends ["POST /api/v3/qualityprofile"];
    radarr_create_release_profile {"resource": {}}
        replies [POST "/api/v3/releaseprofile" => object()]
        sends ["POST /api/v3/releaseprofile"];
    radarr_create_remote_path_mapping {"host": "x", "local_path": "x", "remote_path": "x"}
        replies [POST "/api/v3/remotepathmapping" => object()]
        sends ["POST /api/v3/remotepathmapping"];
    radarr_create_root_folder {"path": "x"}
        replies [POST "/api/v3/rootfolder" => object()]
        sends ["POST /api/v3/rootfolder"];
    radarr_create_tag {"label": "x"}
        replies [POST "/api/v3/tag" => object()]
        sends ["POST /api/v3/tag"];
    radarr_delete_auto_tagging {"id": 1}
        replies [DELETE "/api/v3/autotagging/{id}" => object()]
        sends ["DELETE /api/v3/autotagging/1"];
    radarr_delete_backup {"id": 1}
        replies [DELETE "/api/v3/system/backup/{id}" => object()]
        sends ["DELETE /api/v3/system/backup/1"];
    radarr_delete_custom_format {"id": 1}
        replies [DELETE "/api/v3/customformat/{id}" => object()]
        sends ["DELETE /api/v3/customformat/1"];
    radarr_delete_delay_profile {"id": 1}
        replies [DELETE "/api/v3/delayprofile/{id}" => object()]
        sends ["DELETE /api/v3/delayprofile/1"];
    radarr_delete_exclusion {"id": 1}
        replies [DELETE "/api/v3/exclusions/{id}" => object()]
        sends ["DELETE /api/v3/exclusions/1"];
    radarr_delete_movie {"id": 1}
        replies [DELETE "/api/v3/movie/{id}" => object()]
        sends ["DELETE /api/v3/movie/1?deleteFiles=false&addImportExclusion=false"];
    radarr_delete_movie_file {"id": 1}
        replies [DELETE "/api/v3/moviefile/{id}" => object()]
        sends ["DELETE /api/v3/moviefile/1"];
    radarr_delete_provider {"id": 1, "kind": "indexer"}
        replies [DELETE "/api/v3/indexer/{id}" => object()]
        sends ["DELETE /api/v3/indexer/1"];
    radarr_delete_quality_profile {"id": 1}
        replies [DELETE "/api/v3/qualityprofile/{id}" => object()]
        sends ["DELETE /api/v3/qualityprofile/1"];
    radarr_delete_release_profile {"id": 1}
        replies [DELETE "/api/v3/releaseprofile/{id}" => object()]
        sends ["DELETE /api/v3/releaseprofile/1"];
    radarr_delete_remote_path_mapping {"id": 1}
        replies [DELETE "/api/v3/remotepathmapping/{id}" => object()]
        sends ["DELETE /api/v3/remotepathmapping/1"];
    radarr_delete_root_folder {"id": 1}
        replies [DELETE "/api/v3/rootfolder/{id}" => object()]
        sends ["DELETE /api/v3/rootfolder/1"];
    radarr_delete_tag {"id": 1}
        replies [DELETE "/api/v3/tag/{id}" => object()]
        sends ["DELETE /api/v3/tag/1"];
    radarr_get_api_info {}
        replies [GET "/api" => object()]
        sends ["GET /api"];
    radarr_get_auto_tagging {"id": 1}
        replies [GET "/api/v3/autotagging/{id}" => object()]
        sends ["GET /api/v3/autotagging/1"];
    radarr_get_auto_tagging_schema {}
        replies [GET "/api/v3/autotagging/schema" => list()]
        sends ["GET /api/v3/autotagging/schema"];
    radarr_get_collection {"id": 1}
        replies [GET "/api/v3/collection/{id}" => object()]
        sends ["GET /api/v3/collection/1"];
    radarr_get_command {"id": 1}
        replies [GET "/api/v3/command/{id}" => object()]
        sends ["GET /api/v3/command/1"];
    radarr_get_config {"section": "naming"}
        replies [GET "/api/v3/config/naming" => object()]
        sends ["GET /api/v3/config/naming"];
    radarr_get_custom_format {"id": 1}
        replies [GET "/api/v3/customformat/{id}" => object()]
        sends ["GET /api/v3/customformat/1"];
    radarr_get_custom_format_schema {}
        replies [GET "/api/v3/customformat/schema" => object()]
        sends ["GET /api/v3/customformat/schema"];
    radarr_get_delay_profile {"id": 1}
        replies [GET "/api/v3/delayprofile/{id}" => object()]
        sends ["GET /api/v3/delayprofile/1"];
    radarr_get_exclusion {"id": 1}
        replies [GET "/api/v3/exclusions/{id}" => object()]
        sends ["GET /api/v3/exclusions/1"];
    radarr_get_filesystem_type {"path": "x"}
        replies [GET "/api/v3/filesystem/type" => object()]
        sends ["GET /api/v3/filesystem/type?path=x"];
    radarr_get_log_file {"filename": "radarr.txt"}
        replies [GET "/api/v3/log/file/{filename}" => text("first line\nsecond line\n")]
        sends ["GET /api/v3/log/file/radarr.txt"];
    radarr_get_movie {"id": 1}
        replies [GET "/api/v3/movie/{id}" => object()]
        sends ["GET /api/v3/movie/1"];
    radarr_get_movie_file {"id": 1}
        replies [GET "/api/v3/moviefile/{id}" => object()]
        sends ["GET /api/v3/moviefile/1"];
    radarr_get_naming_config_examples {}
        replies [GET "/api/v3/config/naming/examples" => object()]
        sends ["GET /api/v3/config/naming/examples"];
    radarr_get_provider {"id": 1, "kind": "indexer"}
        replies [GET "/api/v3/indexer/{id}" => object()]
        sends ["GET /api/v3/indexer/1"];
    radarr_get_provider_schema {"kind": "indexer"}
        replies [GET "/api/v3/indexer/schema" => list()]
        sends ["GET /api/v3/indexer/schema"];
    radarr_get_quality_definition {"id": 1}
        replies [GET "/api/v3/qualitydefinition/{id}" => object()]
        sends ["GET /api/v3/qualitydefinition/1"];
    radarr_get_quality_definition_limits {}
        replies [GET "/api/v3/qualitydefinition/limits" => object()]
        sends ["GET /api/v3/qualitydefinition/limits"];
    radarr_get_quality_profile {"id": 1}
        replies [GET "/api/v3/qualityprofile/{id}" => object()]
        sends ["GET /api/v3/qualityprofile/1"];
    radarr_get_quality_profile_schema {}
        replies [GET "/api/v3/qualityprofile/schema" => object()]
        sends ["GET /api/v3/qualityprofile/schema"];
    radarr_get_queue_status {}
        replies [GET "/api/v3/queue/status" => object()]
        sends ["GET /api/v3/queue/status"];
    radarr_get_release_profile {"id": 1}
        replies [GET "/api/v3/releaseprofile/{id}" => object()]
        sends ["GET /api/v3/releaseprofile/1"];
    radarr_get_remote_path_mapping {"id": 1}
        replies [GET "/api/v3/remotepathmapping/{id}" => object()]
        sends ["GET /api/v3/remotepathmapping/1"];
    radarr_get_root_folder {"id": 1}
        replies [GET "/api/v3/rootfolder/{id}" => object()]
        sends ["GET /api/v3/rootfolder/1"];
    radarr_get_system_status {}
        replies [GET "/api/v3/system/status" => object()]
        sends ["GET /api/v3/system/status"];
    radarr_get_tag {"id": 1}
        replies [GET "/api/v3/tag/{id}" => object()]
        sends ["GET /api/v3/tag/1"];
    radarr_get_tag_details {"id": 1}
        replies [GET "/api/v3/tag/detail/{id}" => object()]
        sends ["GET /api/v3/tag/detail/1"];
    radarr_get_task {"id": 1}
        replies [GET "/api/v3/system/task/{id}" => object()]
        sends ["GET /api/v3/system/task/1"];
    radarr_grab_queue_items {"ids": [1]}
        replies [POST "/api/v3/queue/grab/{id}" => object()]
        sends ["POST /api/v3/queue/grab/1"];
    radarr_grab_release {"guid": "x", "indexer_id": 1}
        replies [POST "/api/v3/release" => object()]
        sends ["POST /api/v3/release"];
    radarr_import_movies {"movies": [{"tmdbId": 603}]}
        replies [POST "/api/v3/movie/import" => list()]
        sends ["POST /api/v3/movie/import"];
    radarr_list_auto_tagging {}
        replies [GET "/api/v3/autotagging" => list()]
        sends ["GET /api/v3/autotagging"];
    radarr_list_backups {}
        replies [GET "/api/v3/system/backup" => list()]
        sends ["GET /api/v3/system/backup"];
    radarr_list_blocklist {}
        replies [GET "/api/v3/blocklist" => object()]
        sends ["GET /api/v3/blocklist?page=1&pageSize=25&sortKey=date&sortDirection=descending"];
    radarr_list_calendar {}
        replies [GET "/api/v3/calendar" => list()]
        sends ["GET /api/v3/calendar"];
    radarr_list_collections {}
        replies [GET "/api/v3/collection" => list()]
        sends ["GET /api/v3/collection"];
    radarr_list_commands {}
        replies [GET "/api/v3/command" => list()]
        sends ["GET /api/v3/command"];
    radarr_list_custom_formats {}
        replies [GET "/api/v3/customformat" => list()]
        sends ["GET /api/v3/customformat"];
    radarr_list_delay_profiles {}
        replies [GET "/api/v3/delayprofile" => list()]
        sends ["GET /api/v3/delayprofile"];
    radarr_list_disk_space {}
        replies [GET "/api/v3/diskspace" => list()]
        sends ["GET /api/v3/diskspace"];
    radarr_list_exclusions {}
        replies [GET "/api/v3/exclusions/paged" => object()]
        sends ["GET /api/v3/exclusions/paged?page=1&pageSize=25"];
    radarr_list_filesystem_media_files {"path": "x"}
        replies [GET "/api/v3/filesystem/mediafiles" => list()]
        sends ["GET /api/v3/filesystem/mediafiles?path=x"];
    radarr_list_health_checks {}
        replies [GET "/api/v3/health" => list()]
        sends ["GET /api/v3/health"];
    radarr_list_history {}
        replies [GET "/api/v3/history" => object()]
        sends ["GET /api/v3/history?page=1&pageSize=25&sortKey=date&sortDirection=descending"];
    radarr_list_import_list_movies {}
        replies [GET "/api/v3/importlist/movie" => list()]
        sends ["GET /api/v3/importlist/movie?includeRecommendations=false&includeTrending=false&includePopular=false"];
    radarr_list_indexer_flags {}
        replies [GET "/api/v3/indexerflag" => list()]
        sends ["GET /api/v3/indexerflag"];
    radarr_list_languages {}
        replies [GET "/api/v3/language" => list()]
        sends ["GET /api/v3/language"];
    radarr_list_log_files {}
        replies [GET "/api/v3/log/file" => list()]
        sends ["GET /api/v3/log/file"];
    radarr_list_logs {}
        replies [GET "/api/v3/log" => object()]
        sends ["GET /api/v3/log?page=1&pageSize=25"];
    radarr_list_manual_import {}
        replies [GET "/api/v3/manualimport" => list()]
        sends ["GET /api/v3/manualimport"];
    radarr_list_movie_alternative_titles {}
        replies [GET "/api/v3/alttitle" => list()]
        sends ["GET /api/v3/alttitle"];
    radarr_list_movie_credits {}
        replies [GET "/api/v3/credit" => list()]
        sends ["GET /api/v3/credit"];
    radarr_list_movie_extra_files {"movie_id": 1}
        replies [GET "/api/v3/extrafile" => list()]
        sends ["GET /api/v3/extrafile?movieId=1"];
    radarr_list_movie_files {"movie_ids": [1]}
        replies [GET "/api/v3/moviefile" => list()]
        sends ["GET /api/v3/moviefile?movieId=1"];
    radarr_list_movies {}
        replies [GET "/api/v3/movie" => list()]
        sends ["GET /api/v3/movie"];
    radarr_list_providers {"kind": "indexer"}
        replies [GET "/api/v3/indexer" => list()]
        sends ["GET /api/v3/indexer"];
    radarr_list_quality_definitions {}
        replies [GET "/api/v3/qualitydefinition" => list()]
        sends ["GET /api/v3/qualitydefinition"];
    radarr_list_quality_profiles {}
        replies [GET "/api/v3/qualityprofile" => list()]
        sends ["GET /api/v3/qualityprofile"];
    radarr_list_queue {}
        replies [GET "/api/v3/queue" => object()]
        sends ["GET /api/v3/queue?page=1&pageSize=25"];
    radarr_list_release_profiles {}
        replies [GET "/api/v3/releaseprofile" => list()]
        sends ["GET /api/v3/releaseprofile"];
    radarr_list_remote_path_mappings {}
        replies [GET "/api/v3/remotepathmapping" => list()]
        sends ["GET /api/v3/remotepathmapping"];
    radarr_list_root_folders {}
        replies [GET "/api/v3/rootfolder" => list()]
        sends ["GET /api/v3/rootfolder"];
    radarr_list_tag_details {}
        replies [GET "/api/v3/tag/detail" => list()]
        sends ["GET /api/v3/tag/detail"];
    radarr_list_tags {}
        replies [GET "/api/v3/tag" => list()]
        sends ["GET /api/v3/tag"];
    radarr_list_tasks {}
        replies [GET "/api/v3/system/task" => list()]
        sends ["GET /api/v3/system/task"];
    radarr_list_updates {}
        replies [GET "/api/v3/update" => list()]
        sends ["GET /api/v3/update"];
    radarr_list_wanted_cutoff {}
        replies [GET "/api/v3/wanted/cutoff" => object()]
        sends ["GET /api/v3/wanted/cutoff?page=1&pageSize=25"];
    radarr_list_wanted_missing {}
        replies [GET "/api/v3/wanted/missing" => object()]
        sends ["GET /api/v3/wanted/missing?page=1&pageSize=25"];
    radarr_lookup_movie {"term": "x"}
        replies [GET "/api/v3/movie/lookup" => list()]
        sends ["GET /api/v3/movie/lookup?term=x"];
    radarr_parse_title {"title": "x"}
        replies [GET "/api/v3/parse" => object()]
        sends ["GET /api/v3/parse?title=x"];
    radarr_ping_server {}
        replies [GET "/ping" => object()]
        sends ["GET /ping"];
    radarr_preview_movie_rename {"movie_ids": [1]}
        replies [GET "/api/v3/rename" => list()]
        sends ["GET /api/v3/rename?movieId=1"];
    radarr_refresh_movie {}
        replies [POST "/api/v3/command" => object()]
        sends ["POST /api/v3/command"];
    radarr_remove_blocklist_item {"id": 1}
        replies [DELETE "/api/v3/blocklist/{id}" => object()]
        sends ["DELETE /api/v3/blocklist/1"];
    radarr_remove_queue_items {"ids": [1]}
        replies [DELETE "/api/v3/queue/{id}" => object()]
        sends ["DELETE /api/v3/queue/1?removeFromClient=true&blocklist=false&skipRedownload=false"];
    radarr_rename_files {"movie_id": 1}
        replies [POST "/api/v3/command" => object()]
        sends ["POST /api/v3/command"];
    radarr_reorder_delay_profile {"id": 1}
        replies [PUT "/api/v3/delayprofile/reorder/{id}" => list()]
        sends ["PUT /api/v3/delayprofile/reorder/1"];
    radarr_reprocess_manual_import {"files": [{"path": "/downloads/x.mkv"}]}
        replies [POST "/api/v3/manualimport" => list()]
        sends ["POST /api/v3/manualimport"];
    radarr_rescan_movie {}
        replies [POST "/api/v3/command" => object()]
        sends ["POST /api/v3/command"];
    radarr_restart_server {}
        replies [POST "/api/v3/system/restart" => object()]
        sends ["POST /api/v3/system/restart"];
    radarr_restore_backup {"id": 1}
        replies [POST "/api/v3/system/backup/restore/{id}" => object()]
        sends ["POST /api/v3/system/backup/restore/1"];
    radarr_retry_history_item {"id": 1}
        replies [POST "/api/v3/history/failed/{id}" => object()]
        sends ["POST /api/v3/history/failed/1"];
    radarr_run_command {"name": "x"}
        replies [POST "/api/v3/command" => object()]
        sends ["POST /api/v3/command"];
    radarr_search_cutoff_unmet {}
        replies [POST "/api/v3/command" => object()]
        sends ["POST /api/v3/command"];
    radarr_search_missing {}
        replies [POST "/api/v3/command" => object()]
        sends ["POST /api/v3/command"];
    radarr_search_movie {"movie_ids": [1]}
        replies [POST "/api/v3/command" => object()]
        sends ["POST /api/v3/command"];
    radarr_search_releases {"movie_id": 1}
        replies [GET "/api/v3/release" => list()]
        sends ["GET /api/v3/release?movieId=1"];
    radarr_set_config {"config": {"id": 1}, "section": "naming"}
        replies [PUT "/api/v3/config/naming/{id}" => object()]
        sends ["PUT /api/v3/config/naming/1"];
    radarr_set_host_config {"config": {"id": 1}}
        replies [PUT "/api/v3/config/host/{id}" => object()]
        sends ["PUT /api/v3/config/host/1"];
    radarr_set_movie_monitored {"id": 1, "monitored": false}
        replies [GET "/api/v3/movie/{id}" => object(), PUT "/api/v3/movie/{id}" => object()]
        sends ["GET /api/v3/movie/1", "PUT /api/v3/movie/1?moveFiles=false"];
    radarr_shutdown_server {}
        replies [POST "/api/v3/system/shutdown" => object()]
        sends ["POST /api/v3/system/shutdown"];
    radarr_sync_rss {}
        replies [POST "/api/v3/command" => object()]
        sends ["POST /api/v3/command"];
    radarr_test_all_providers {"kind": "indexer"}
        replies [POST "/api/v3/indexer/testall" => list()]
        sends ["POST /api/v3/indexer/testall"];
    radarr_test_provider {"id": 1, "kind": "indexer"}
        replies [GET "/api/v3/indexer/{id}" => object(), POST "/api/v3/indexer/test" => object()]
        sends ["GET /api/v3/indexer/1", "POST /api/v3/indexer/test"];
    radarr_update_auto_tagging {"id": 1, "resource": {}}
        replies [PUT "/api/v3/autotagging/{id}" => object()]
        sends ["PUT /api/v3/autotagging/1"];
    radarr_update_collection {"id": 1, "resource": {}}
        replies [PUT "/api/v3/collection/{id}" => object()]
        sends ["PUT /api/v3/collection/1"];
    radarr_update_custom_format {"id": 1, "resource": {}}
        replies [PUT "/api/v3/customformat/{id}" => object()]
        sends ["PUT /api/v3/customformat/1"];
    radarr_update_delay_profile {"id": 1, "resource": {}}
        replies [PUT "/api/v3/delayprofile/{id}" => object()]
        sends ["PUT /api/v3/delayprofile/1"];
    radarr_update_exclusion {"id": 1, "resource": {}}
        replies [PUT "/api/v3/exclusions/{id}" => object()]
        sends ["PUT /api/v3/exclusions/1"];
    radarr_update_movie {"id": 1, "resource": {}}
        replies [PUT "/api/v3/movie/{id}" => object()]
        sends ["PUT /api/v3/movie/1?moveFiles=false"];
    radarr_update_movie_file {"id": 1, "resource": {}}
        replies [PUT "/api/v3/moviefile/{id}" => object()]
        sends ["PUT /api/v3/moviefile/1"];
    radarr_update_provider {"id": 1, "kind": "indexer", "resource": {}}
        replies [PUT "/api/v3/indexer/{id}" => object()]
        sends ["PUT /api/v3/indexer/1"];
    radarr_update_quality_definition {"id": 1, "resource": {}}
        replies [PUT "/api/v3/qualitydefinition/{id}" => object()]
        sends ["PUT /api/v3/qualitydefinition/1"];
    radarr_update_quality_profile {"id": 1, "resource": {}}
        replies [PUT "/api/v3/qualityprofile/{id}" => object()]
        sends ["PUT /api/v3/qualityprofile/1"];
    radarr_update_release_profile {"id": 1, "resource": {}}
        replies [PUT "/api/v3/releaseprofile/{id}" => object()]
        sends ["PUT /api/v3/releaseprofile/1"];
    radarr_update_remote_path_mapping {"host": "x", "id": 1, "local_path": "x", "remote_path": "x"}
        replies [PUT "/api/v3/remotepathmapping/{id}" => object()]
        sends ["PUT /api/v3/remotepathmapping/1"];
    radarr_update_tag {"id": 1, "label": "x"}
        replies [PUT "/api/v3/tag/{id}" => object()]
        sends ["PUT /api/v3/tag/1"];
}
