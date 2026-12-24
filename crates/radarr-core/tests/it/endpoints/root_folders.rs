use super::{Matching, requests_matching};
use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

#[tokio::test]
async fn root_folders_parses_list() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!([
        {"id": 1, "path": "/movies", "accessible": true, "freeSpace": 1024},
        {"id": 2, "path": "/archive", "accessible": false, "freeSpace": 2048}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/rootfolder",
        Canned::status(200).with_json(&fixture),
    );

    let folders = common::client(&server).root_folders().list().await.unwrap();
    let expected: Vec<models::RootFolderResource> = serde_json::from_value(fixture).unwrap();
    assert_eq!(folders, expected);
    common::assert_query(&server, "GET", "/api/v3/rootfolder", &[]);
}

#[tokio::test]
async fn root_folder_get_parses_single() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/rootfolder/1",
        Canned::status(200).with_json(&serde_json::json!(
            {"id": 1, "path": "/movies", "accessible": true, "freeSpace": 1024}
        )),
    );

    let folder = common::client(&server)
        .root_folders()
        .get(common::id(1))
        .await
        .unwrap();
    assert_eq!(folder.id, Some(common::id(1)));
    common::assert_query(&server, "GET", "/api/v3/rootfolder/1", &[]);
}

#[tokio::test]
async fn root_folder_add_posts_path() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/rootfolder",
        Canned::status(201).with_json(&serde_json::json!({"id": 7, "path": "/data/movies"})),
    );

    let folder = common::client(&server)
        .root_folders()
        .create(models::RootFolderResource {
            path: Some("/data/movies".to_string()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(folder.id, Some(common::id(7)));
    common::assert_query(&server, "POST", "/api/v3/rootfolder", &[]);
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/rootfolder",
            &Matching {
                body: Some(&serde_json::json!({ "path": "/data/movies" })),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}

#[tokio::test]
async fn root_folder_delete_issues_delete() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::DELETE, "/api/v3/rootfolder/2", Canned::status(200));

    common::client(&server)
        .root_folders()
        .delete(common::id(2))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/rootfolder/2", &[]);
}
