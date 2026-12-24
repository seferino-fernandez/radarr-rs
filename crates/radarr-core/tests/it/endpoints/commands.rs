use super::{Matching, requests_matching};
use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Error, Method, models};

#[tokio::test]
async fn command_list_parses_resources() {
    let (server, client) = common::server();
    let fixture = common::fixture("command_list/rss_sync_and_backup");
    server.respond(Method::GET, "/api/v3/command", Canned::json(&fixture));

    let cmds = client.commands().list().await.unwrap();
    assert_eq!(cmds.len(), 2);
    assert_eq!(cmds[0].id, Some(common::id(1)));
    assert_eq!(
        cmds,
        serde_json::from_value::<Vec<models::CommandResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/command", &[]);
}

#[tokio::test]
async fn command_cancel_sends_delete() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/command/42", Canned::ok());

    client.commands().cancel(common::id(42)).await.unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/command/42", &[]);
}

#[tokio::test]
async fn command_movies_search_posts_name_and_movie_ids() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({ "name": "MoviesSearch", "movieIds": [1, 2] });
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&serde_json::json!({
            "id": 9, "name": "MoviesSearch", "status": "queued"
        })),
    );

    let cmd = client
        .commands()
        .movies_search(vec![common::id(1), common::id(2)])
        .await
        .unwrap();
    assert_eq!(cmd.id, Some(common::id(9)));
    assert_eq!(cmd.name, Some("MoviesSearch".to_owned()));
    assert_eq!(cmd.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/command")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/command"
    );
}

#[tokio::test]
async fn command_rescan_movie_posts_singular_movie_id() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({ "name": "RescanMovie", "movieId": 5 });
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&serde_json::json!({
            "id": 3, "name": "RescanMovie", "status": "queued"
        })),
    );

    let cmd = client
        .commands()
        .rescan_movie(Some(common::id(5)))
        .await
        .unwrap();
    assert_eq!(cmd.id, Some(common::id(3)));
    assert_eq!(cmd.name, Some("RescanMovie".to_owned()));
    assert_eq!(cmd.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/command")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/command"
    );
}

#[tokio::test]
async fn command_refresh_movie_omits_movie_ids_when_none() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({ "name": "RefreshMovie" });
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&serde_json::json!({
            "id": 4, "name": "RefreshMovie", "status": "queued"
        })),
    );

    let cmd = client.commands().refresh_movie(None).await.unwrap();
    assert_eq!(cmd.id, Some(common::id(4)));
    assert_eq!(cmd.name, Some("RefreshMovie".to_owned()));
    assert_eq!(cmd.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/command")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/command"
    );
}

#[tokio::test]
async fn command_get_parses_resource() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/command/7",
        Canned::json(&serde_json::json!({
            "id": 7, "name": "RssSync", "status": "completed"
        })),
    );

    let cmd = client.commands().get(common::id(7)).await.unwrap();
    assert_eq!(cmd.id, Some(common::id(7)));
    assert_eq!(cmd.name, Some("RssSync".to_owned()));
    assert_eq!(cmd.status, Some(models::CommandStatus::Completed));
    common::assert_query(&server, "GET", "/api/v3/command/7", &[]);
}

#[tokio::test]
async fn command_rescan_movie_omits_movie_id_when_none() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({ "name": "RescanMovie" });
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&serde_json::json!({
            "id": 8, "name": "RescanMovie", "status": "queued"
        })),
    );

    let cmd = client.commands().rescan_movie(None).await.unwrap();
    assert_eq!(cmd.id, Some(common::id(8)));
    assert_eq!(cmd.name, Some("RescanMovie".to_owned()));
    assert_eq!(cmd.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/command")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/command"
    );
}

#[tokio::test]
async fn manual_import_run_posts_manual_import_command_and_parses_resource() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&serde_json::json!({
            "id": 51,
            "name": "ManualImport",
            "commandName": "Manual Import",
            "priority": "high",
            "status": "queued",
            "queued": "2026-10-19T10:00:00Z",
            "trigger": "manual",
            "sendUpdatesToClient": true,
            "updateScheduledTask": true
        })),
    );

    let file = models::ManualImportFile {
        path: Some("/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv".to_string()),
        folder_name: Some("Heat.1995.1080p".to_string()),
        movie_id: Some(common::id(12)),
        release_group: Some("GRP".to_string()),
        indexer_flags: Some(0),
        download_id: Some("ABC123".to_string()),
        ..models::ManualImportFile::default()
    };
    let command = common::client(&server)
        .commands()
        .manual_import(vec![file], models::ImportMode::Move)
        .await
        .unwrap();
    assert_eq!(command.id, Some(common::id(51)));
    assert_eq!(command.name, Some("ManualImport".to_string()));
    assert_eq!(command.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/command",
            &Matching {
                body: Some(&serde_json::json!({
                    "name": "ManualImport",
                    "files": [{
                        "path": "/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv",
                        "folderName": "Heat.1995.1080p",
                        "movieId": 12,
                        "releaseGroup": "GRP",
                        "indexerFlags": 0,
                        "downloadId": "ABC123"
                    }],
                    "importMode": "move"
                })),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn manual_import_run_rejects_bad_files_without_a_request() {
    let server = radarr_core::testing::InMemory::new();
    server.fallback(Canned::status(201));
    let client = common::client(&server);
    let file = |path: Option<&str>, movie_id: Option<i32>| models::ManualImportFile {
        path: path.map(str::to_string),
        movie_id: movie_id.map(common::id),
        ..models::ManualImportFile::default()
    };

    for (files, expected) in [
        (vec![], "manual import needs at least one file"),
        (
            vec![file(None, Some(12))],
            "manual import file 0 has no path",
        ),
        (
            vec![file(Some(""), Some(12))],
            "manual import file 0 has no path",
        ),
        (
            vec![
                file(Some("/downloads/a.mkv"), Some(12)),
                file(Some("/downloads/b.mkv"), None),
            ],
            "manual import file 1 (/downloads/b.mkv) has no movie id",
        ),
    ] {
        let err = client
            .commands()
            .manual_import(files, models::ImportMode::Copy)
            .await
            .unwrap_err();
        assert!(
            matches!(&err, Error::InvalidInput { message, .. } if message == expected),
            "expected InvalidInput({expected:?}), got {err:?}"
        );
    }
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn command_missing_search_posts_name() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(
            &serde_json::json!({ "id": 73, "name": "MissingMoviesSearch", "status": "queued" }),
        ),
    );
    let command = common::client(&server)
        .commands()
        .missing_search()
        .await
        .unwrap();
    assert_eq!(command.id, Some(common::id(73)));
    assert_eq!(command.name, Some("MissingMoviesSearch".to_owned()));
    assert_eq!(command.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/command",
            &Matching {
                body: Some(&serde_json::json!({"name": "MissingMoviesSearch"}),),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn command_cutoff_search_posts_name() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(
            &serde_json::json!({ "id": 73, "name": "CutoffUnmetMoviesSearch", "status": "queued" }),
        ),
    );
    let command = common::client(&server)
        .commands()
        .cutoff_search()
        .await
        .unwrap();
    assert_eq!(command.id, Some(common::id(73)));
    assert_eq!(command.name, Some("CutoffUnmetMoviesSearch".to_owned()));
    assert_eq!(command.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/command",
            &Matching {
                body: Some(&serde_json::json!({"name": "CutoffUnmetMoviesSearch"}),),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn command_rename_movie_posts_movie_ids() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201)
            .with_json(&serde_json::json!({ "id": 73, "name": "RenameMovie", "status": "queued" })),
    );
    let command = common::client(&server)
        .commands()
        .rename_movie(common::id(12))
        .await
        .unwrap();
    assert_eq!(command.id, Some(common::id(73)));
    assert_eq!(command.name, Some("RenameMovie".to_owned()));
    assert_eq!(command.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/command",
            &Matching {
                body: Some(&serde_json::json!({"name": "RenameMovie", "movieIds": [12]}),),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn command_refresh_movie_posts_movie_ids() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(
            &serde_json::json!({ "id": 73, "name": "RefreshMovie", "status": "queued" }),
        ),
    );
    let command = common::client(&server)
        .commands()
        .refresh_movie(Some(common::id(12)))
        .await
        .unwrap();
    assert_eq!(command.id, Some(common::id(73)));
    assert_eq!(command.name, Some("RefreshMovie".to_owned()));
    assert_eq!(command.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/command",
            &Matching {
                body: Some(&serde_json::json!({"name": "RefreshMovie", "movieIds": [12]}),),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn command_rss_sync_posts_name() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201)
            .with_json(&serde_json::json!({ "id": 73, "name": "RssSync", "status": "queued" })),
    );
    let command = common::client(&server).commands().rss_sync().await.unwrap();
    assert_eq!(command.id, Some(common::id(73)));
    assert_eq!(command.name, Some("RssSync".to_owned()));
    assert_eq!(command.status, Some(models::CommandStatus::Queued));
    common::assert_query(&server, "POST", "/api/v3/command", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/command",
            &Matching {
                body: Some(&serde_json::json!({"name": "RssSync"})),
                ..Matching::default()
            }
        ),
        1
    );
}
