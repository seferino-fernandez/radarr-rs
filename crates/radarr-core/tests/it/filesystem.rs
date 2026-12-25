//! Filesystem request and response contracts.

use std::assert_matches;

use crate::common;

use radarr_core::Method;
use radarr_core::testing::{Canned, InMemory};
use radarr_core::{Error, RadarrClient, models::*};
use serde_json::json;

/// Answers `GET route` with `body`.
fn setup(route: &str, body: &serde_json::Value) -> (InMemory, RadarrClient) {
    let server = InMemory::new();
    server.respond(Method::GET, route, Canned::json(body));
    let client = common::client(&server);
    (server, client)
}

#[tokio::test]
async fn browse_none_sends_no_query() {
    let (server, client) = setup("/api/v3/filesystem", &json!({}));
    assert_eq!(
        client
            .filesystem()
            .browse(radarr_core::client::BrowseQuery::default())
            .await
            .unwrap()
            .into_inner(),
        FileSystemResult::default()
    );
    common::assert_query(&server, "GET", "/api/v3/filesystem", &[]);
    common::assert_count(&server, &Method::GET, "/api/v3/filesystem", 1);
}

#[tokio::test]
async fn browse_true_sends_exact_query() {
    let (server, client) = setup("/api/v3/filesystem", &json!({}));
    client
        .filesystem()
        .browse(radarr_core::client::BrowseQuery {
            path: Some("/media/Movie A/".to_owned()),
            include_files: Some(true),
            allow_folders_without_trailing_slashes: Some(true),
        })
        .await
        .unwrap();
    common::assert_query(
        &server,
        "GET",
        "/api/v3/filesystem",
        &[
            ("path", "/media/Movie A/"),
            ("includeFiles", "true"),
            ("allowFoldersWithoutTrailingSlashes", "true"),
        ],
    );
    common::assert_count(&server, &Method::GET, "/api/v3/filesystem", 1);
}

#[tokio::test]
async fn browse_false_sends_exact_query() {
    let (server, client) = setup("/api/v3/filesystem", &json!({}));
    client
        .filesystem()
        .browse(radarr_core::client::BrowseQuery {
            path: Some("/other/".to_owned()),
            include_files: Some(false),
            allow_folders_without_trailing_slashes: Some(false),
        })
        .await
        .unwrap();
    common::assert_query(
        &server,
        "GET",
        "/api/v3/filesystem",
        &[
            ("path", "/other/"),
            ("includeFiles", "false"),
            ("allowFoldersWithoutTrailingSlashes", "false"),
        ],
    );
    common::assert_count(&server, &Method::GET, "/api/v3/filesystem", 1);
}

/// A root-level entry, whose name is its path without the slashes.
#[expect(clippy::unwrap_used, reason = "callers pass RFC 3339 literals")]
fn entry(
    kind: FileSystemEntityType,
    path: &str,
    extension: Option<&str>,
    size: i64,
    date: &str,
) -> FileSystemModel {
    FileSystemModel {
        r#type: Some(kind),
        name: Some(path.trim_matches('/').into()),
        path: Some(path.into()),
        extension: extension.map(str::to_owned),
        size: Some(size),
        last_modified: Some(date.parse().unwrap()),
        ..Default::default()
    }
}

#[tokio::test]
async fn browse_parses_complete_ordered_listing() {
    let (server, client) = setup(
        "/api/v3/filesystem",
        &json!({
            "parent": "/", "directories": [
                {"type":"folder","name":"Zulu","path":"/Zulu/","extension":null,"size":0,"lastModified":"2026-01-02T03:04:05Z"},
                {"type":"drive","name":"Alpha","path":"/Alpha/","extension":"","size":123,"lastModified":"2025-05-06T07:08:09+02:00"}
            ], "files": [
                {"type":"file","name":"z.mkv","path":"/z.mkv","extension":".mkv","size":9_876_543_210_i64,"lastModified":"2024-02-03T04:05:06Z"},
                {"type":"parent","name":"a.mp4","path":"/a.mp4","extension":".mp4","size":42,"lastModified":"2023-03-04T05:06:07-07:00"}
            ]
        }),
    );
    let actual = client
        .filesystem()
        .browse(radarr_core::client::BrowseQuery::default())
        .await
        .unwrap();
    assert_eq!(actual.parent, Some("/".into()));
    assert_eq!(
        actual.directories,
        Some(vec![
            entry(
                FileSystemEntityType::Folder,
                "/Zulu/",
                None,
                0,
                "2026-01-02T03:04:05Z"
            ),
            entry(
                FileSystemEntityType::Drive,
                "/Alpha/",
                Some(""),
                123,
                "2025-05-06T07:08:09+02:00"
            )
        ])
    );
    assert_eq!(
        actual.files,
        Some(vec![
            entry(
                FileSystemEntityType::File,
                "/z.mkv",
                Some(".mkv"),
                9_876_543_210,
                "2024-02-03T04:05:06Z"
            ),
            entry(
                FileSystemEntityType::Parent,
                "/a.mp4",
                Some(".mp4"),
                42,
                "2023-03-04T05:06:07-07:00"
            )
        ])
    );
    common::assert_query(&server, "GET", "/api/v3/filesystem", &[]);
    common::assert_count(&server, &Method::GET, "/api/v3/filesystem", 1);
}

#[tokio::test]
async fn browse_reads_null_collections_as_absent() {
    let (server, client) = setup(
        "/api/v3/filesystem",
        &json!({"parent":null,"directories":null,"files":null}),
    );
    assert_eq!(
        client
            .filesystem()
            .browse(radarr_core::client::BrowseQuery::default())
            .await
            .unwrap()
            .into_inner(),
        FileSystemResult::default()
    );
    common::assert_query(&server, "GET", "/api/v3/filesystem", &[]);
    common::assert_count(&server, &Method::GET, "/api/v3/filesystem", 1);
}

#[tokio::test]
async fn type_folder_sends_path_and_parses() {
    let (server, client) = setup("/api/v3/filesystem/type", &json!({"type":"folder"}));
    assert_eq!(
        client
            .filesystem()
            .kind("/media/Movie A/")
            .await
            .unwrap()
            .into_inner(),
        FileSystemTypeResource {
            r#type: Some(FileSystemEntityType::Folder),
            ..Default::default()
        }
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/filesystem/type",
        &[("path", "/media/Movie A/")],
    );
    common::assert_count(&server, &Method::GET, "/api/v3/filesystem/type", 1);
}

#[tokio::test]
async fn type_drive_sends_different_path_and_parses() {
    let (server, client) = setup("/api/v3/filesystem/type", &json!({"type":"drive"}));
    assert_eq!(
        client.filesystem().kind("D:\\").await.unwrap().into_inner(),
        FileSystemTypeResource {
            r#type: Some(FileSystemEntityType::Drive),
            ..Default::default()
        }
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/filesystem/type",
        &[("path", "D:\\")],
    );
    common::assert_count(&server, &Method::GET, "/api/v3/filesystem/type", 1);
}

#[tokio::test]
async fn media_files_sends_path_and_parses_full_entries() {
    let (server, client) = setup(
        "/api/v3/filesystem/mediafiles",
        &json!([
            {"path":"/incoming/z/z.mkv","relativePath":"z/z.mkv","name":"z.mkv"},
            {"path":"/incoming/a.mp4","relativePath":"a.mp4","name":"a.mp4"}
        ]),
    );
    assert_eq!(
        common::values(client.filesystem().media_files("/incoming/").await.unwrap()),
        vec![
            FileSystemMediaFileResource {
                path: Some("/incoming/z/z.mkv".into()),
                relative_path: Some("z/z.mkv".into()),
                name: Some("z.mkv".into()),
                ..Default::default()
            },
            FileSystemMediaFileResource {
                path: Some("/incoming/a.mp4".into()),
                relative_path: Some("a.mp4".into()),
                name: Some("a.mp4".into()),
                ..Default::default()
            }
        ]
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/filesystem/mediafiles",
        &[("path", "/incoming/")],
    );
    common::assert_count(&server, &Method::GET, "/api/v3/filesystem/mediafiles", 1);
}

#[tokio::test]
async fn filesystem_not_found_stays_api_error() {
    for route in [
        "/api/v3/filesystem",
        "/api/v3/filesystem/type",
        "/api/v3/filesystem/mediafiles",
    ] {
        let server = InMemory::new();
        server.respond(Method::GET, route, Canned::status(404));
        let client = common::client(&server);
        let error = match route {
            "/api/v3/filesystem" => client
                .filesystem()
                .browse(radarr_core::client::BrowseQuery::default())
                .await
                .unwrap_err(),
            "/api/v3/filesystem/type" => client.filesystem().kind("/missing").await.unwrap_err(),
            _ => client
                .filesystem()
                .media_files("/missing")
                .await
                .unwrap_err(),
        };
        assert_matches!(error, Error::Api(_));
    }
}
