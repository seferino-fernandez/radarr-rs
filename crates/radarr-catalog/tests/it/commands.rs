use radarr_catalog::Operation;
use radarr_catalog::ops::commands::{self, CommandFilter, ManualImport};
use radarr_core::models::{CommandStatus, CommandTrigger, ImportMode, ManualImportFile};
use serde_json::{Value, json};

use crate::common::{self, id, sent};
use crate::fixtures::fixture;

const COMMAND: &str = "/api/v3/command";

/// Answers `POST /api/v3/command` with a queued command whose id is 9.
fn queues(server: &radarr_core::testing::InMemory) {
    common::ok(server, "POST", COMMAND, &fixture("command/queued"));
}

fn queued(operation: &str) -> Value {
    json!({ "operation": operation, "commandIds": [9], "count": 1, "queued": true })
}

#[tokio::test]
async fn list_commands_reads_every_command_and_keeps_the_matching_ones() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        COMMAND,
        &json!([
            { "id": 1, "name": "RssSync", "status": "completed", "trigger": "scheduled" },
            { "id": 2, "name": "MoviesSearch", "status": "started", "trigger": "manual" },
            { "id": 3, "name": "RefreshMovie", "status": "started", "trigger": "manual" }
        ]),
    );

    let output = commands::List::handle(
        &client,
        CommandFilter {
            status: Some(CommandStatus::Started),
            trigger: Some(CommandTrigger::Manual),
            name: Some("search".to_owned()),
        },
    )
    .await
    .unwrap();

    assert_eq!(common::received(&server), [sent("GET", COMMAND, &[])]);
    assert_eq!(
        output.as_value(),
        &json!([{ "id": 2, "name": "MoviesSearch", "status": "started", "trigger": "manual" }])
    );
}

#[tokio::test]
async fn list_commands_without_filters_keeps_every_command() {
    let (server, client) = common::start();
    common::ok(&server, "GET", COMMAND, &json!([{ "id": 1 }, { "id": 2 }]));

    let output = commands::List::handle(&client, CommandFilter::default())
        .await
        .unwrap();

    assert_eq!(output.as_value().as_array().map(Vec::len), Some(2));
}

#[tokio::test]
async fn get_command_reads_one_command() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/command/9",
        &json!({ "id": 9, "status": "completed" }),
    );

    let output = commands::Get::handle(&client, id(9)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/command/9", &[])]
    );
    assert_eq!(output.as_value()["status"], "completed");
}

#[tokio::test]
async fn cancel_command_deletes_it_and_reports_the_id() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/command/9");

    let output = commands::Cancel::handle(&client, id(9)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/command/9", &[])]
    );
    assert_eq!(
        output.as_value(),
        &json!({ "operation": "cancel", "commandIds": [9], "count": 1, "queued": false })
    );
}

#[tokio::test]
async fn search_movie_queues_a_movies_search() {
    let (server, client) = common::start();
    queues(&server);

    let output = commands::SearchMovies::handle(&client, vec![id(5), id(6)])
        .await
        .unwrap();

    assert_eq!(common::received(&server), [sent("POST", COMMAND, &[])]);
    assert_eq!(
        common::body(&server, 0),
        json!({ "name": "MoviesSearch", "movieIds": [5, 6] })
    );
    assert_eq!(output.as_value(), &queued("search"));
}

#[tokio::test]
async fn search_movie_without_movies_sends_nothing() {
    let (server, client) = common::start();

    commands::SearchMovies::handle(&client, Vec::new())
        .await
        .unwrap_err();

    assert_eq!(common::received(&server), []);
}

#[tokio::test]
async fn search_missing_queues_a_missing_movies_search() {
    let (server, client) = common::start();
    queues(&server);

    let output = commands::SearchMissing::handle(&client, ()).await.unwrap();

    assert_eq!(common::received(&server), [sent("POST", COMMAND, &[])]);
    assert_eq!(
        common::body(&server, 0),
        json!({ "name": "MissingMoviesSearch" })
    );
    assert_eq!(output.as_value(), &queued("search"));
}

#[tokio::test]
async fn refresh_movie_queues_a_refresh_of_one_movie_or_all() {
    let (server, client) = common::start();
    queues(&server);

    let output = commands::Refresh::handle(&client, Some(id(5)))
        .await
        .unwrap();
    commands::Refresh::handle(&client, None).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("POST", COMMAND, &[]), sent("POST", COMMAND, &[])]
    );
    assert_eq!(
        common::body(&server, 0),
        json!({ "name": "RefreshMovie", "movieIds": [5] })
    );
    assert_eq!(common::body(&server, 1), json!({ "name": "RefreshMovie" }));
    assert_eq!(output.as_value(), &queued("refresh"));
}

#[tokio::test]
async fn rescan_movie_queues_a_rescan_of_one_movie_or_all() {
    let (server, client) = common::start();
    queues(&server);

    let output = commands::Rescan::handle(&client, Some(id(5)))
        .await
        .unwrap();
    commands::Rescan::handle(&client, None).await.unwrap();

    assert_eq!(
        common::body(&server, 0),
        json!({ "name": "RescanMovie", "movieId": 5 })
    );
    assert_eq!(common::body(&server, 1), json!({ "name": "RescanMovie" }));
    assert_eq!(output.as_value(), &queued("rescan"));
}

#[tokio::test]
async fn rename_files_queues_a_rename_of_the_movie() {
    let (server, client) = common::start();
    queues(&server);

    let output = commands::Rename::handle(&client, id(5)).await.unwrap();

    assert_eq!(common::received(&server), [sent("POST", COMMAND, &[])]);
    assert_eq!(
        common::body(&server, 0),
        json!({ "name": "RenameMovie", "movieIds": [5] })
    );
    assert_eq!(output.as_value(), &queued("rename"));
}

#[tokio::test]
async fn sync_rss_queues_an_rss_sync() {
    let (server, client) = common::start();
    queues(&server);

    let output = commands::RssSync::handle(&client, ()).await.unwrap();

    assert_eq!(common::body(&server, 0), json!({ "name": "RssSync" }));
    assert_eq!(output.as_value(), &queued("rss-sync"));
}

#[tokio::test]
async fn run_command_sends_the_body_fields_next_to_the_name() {
    let (server, client) = common::start();
    queues(&server);

    let output = commands::Run::handle(
        &client,
        (
            "DownloadedMoviesScan".to_owned(),
            Some(json!({ "path": "/downloads" })),
        ),
    )
    .await
    .unwrap();

    assert_eq!(common::received(&server), [sent("POST", COMMAND, &[])]);
    assert_eq!(
        common::body(&server, 0),
        json!({ "name": "DownloadedMoviesScan", "path": "/downloads" })
    );
    assert_eq!(output.as_value(), &queued("run"));
}

#[tokio::test]
async fn a_queued_command_without_an_id_is_still_counted_as_queued() {
    let (server, client) = common::start();
    common::ok(&server, "POST", COMMAND, &json!({ "name": "RssSync" }));

    let output = commands::RssSync::handle(&client, ()).await.unwrap();

    assert_eq!(
        output.as_value(),
        &json!({ "operation": "rss-sync", "count": 1, "queued": true })
    );
}

#[tokio::test]
async fn commit_manual_import_queues_the_files_with_their_import_mode() {
    let (server, client) = common::start();
    queues(&server);

    let output = commands::CommitManualImport::handle(
        &client,
        ManualImport {
            files: vec![ManualImportFile {
                path: Some("/downloads/heat.mkv".to_owned()),
                movie_id: Some(id(5)),
                ..ManualImportFile::default()
            }],
            import_mode: ImportMode::Copy,
        },
    )
    .await
    .unwrap();

    assert_eq!(common::received(&server), [sent("POST", COMMAND, &[])]);
    assert_eq!(
        common::body(&server, 0),
        json!({
            "name": "ManualImport",
            "files": [{ "path": "/downloads/heat.mkv", "movieId": 5 }],
            "importMode": "copy"
        })
    );
    assert_eq!(output.as_value(), &queued("import"));
}

#[cfg(feature = "mcp")]
#[tokio::test]
async fn commit_manual_import_as_a_tool_imports_candidates_by_their_movie() {
    use radarr_catalog::mcp::McpOperation;

    let (server, client) = common::start();
    queues(&server);
    let args = serde_json::from_value(json!({
        "files": [{ "path": "/downloads/heat.mkv", "movie": { "id": 12 }, "rejections": [] }],
        "import_mode": "move"
    }))
    .unwrap();

    commands::CommitManualImport::handle_tool(&client, args)
        .await
        .unwrap();

    assert_eq!(
        common::body(&server, 0),
        json!({
            "name": "ManualImport",
            "files": [{ "path": "/downloads/heat.mkv", "movieId": 12 }],
            "importMode": "move"
        })
    );
}
