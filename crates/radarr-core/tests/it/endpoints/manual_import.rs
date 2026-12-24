use super::{Matching, requests_matching};
use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

#[tokio::test]
async fn manual_imports_forwards_filters() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/manualimport",
        Canned::json(&serde_json::json!([{"id": 3, "name": "Heat.mkv", "size": 1024}])),
    );

    let query = radarr_core::client::ManualImportQuery {
        folder: Some("/downloads/heat".to_string()),
        movie_id: Some(common::id(12)),
        filter_existing_files: Some(true),
        ..radarr_core::client::ManualImportQuery::default()
    };
    let candidates = common::client(&server)
        .manual_import()
        .list(query)
        .await
        .unwrap();
    common::assert_query(
        &server,
        "GET",
        "/api/v3/manualimport",
        &[
            ("folder", "/downloads/heat"),
            ("movieId", "12"),
            ("filterExistingFiles", "true"),
        ],
    );
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].name, Some("Heat.mkv".to_string()));
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/manualimport",
            &Matching {
                query: &[
                    ("folder", "/downloads/heat"),
                    ("movieId", "12"),
                    ("filterExistingFiles", "true")
                ],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn manual_imports_forwards_every_filter_in_order() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/manualimport",
        Canned::json(&serde_json::json!([
            {"id": 3, "name": "Heat.mkv", "size": 1024},
            {"id": 4, "name": "Heat.alt.mkv", "size": 2048}
        ])),
    );

    let query = radarr_core::client::ManualImportQuery {
        folder: Some("/downloads/heat".to_string()),
        download_id: Some("SABnzbd_nzo_abc123".to_string()),
        movie_id: Some(common::id(12)),
        filter_existing_files: Some(false),
    };
    let candidates = common::client(&server)
        .manual_import()
        .list(query)
        .await
        .unwrap();
    common::assert_query(
        &server,
        "GET",
        "/api/v3/manualimport",
        &[
            ("folder", "/downloads/heat"),
            ("downloadId", "SABnzbd_nzo_abc123"),
            ("movieId", "12"),
            ("filterExistingFiles", "false"),
        ],
    );
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0].name, Some("Heat.mkv".to_string()));
    assert_eq!(candidates[1].name, Some("Heat.alt.mkv".to_string()));
    assert!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/manualimport",
            &Matching {
                query: &[
                    ("folder", "/downloads/heat"),
                    ("downloadId", "SABnzbd_nzo_abc123"),
                    ("movieId", "12"),
                    ("filterExistingFiles", "false")
                ],
                ..Matching::default()
            }
        ) > 0,
        "no matching GET request"
    );
}

#[tokio::test]
async fn manual_import_reprocess_posts_array_and_returns_items_with_rejections() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(Method::POST, "/api/v3/manualimport", Canned::json(&serde_json::json!([{
            "id": 0,
            "path": "/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv",
            "movieId": 12,
            "movie": { "id": 12, "title": "Heat", "tmdbId": 949 },
            "quality": {
                "quality": { "id": 7, "name": "Bluray-1080p", "source": "bluray", "resolution": 1080, "modifier": "none" },
                "revision": { "version": 1, "real": 0, "isRepack": false }
            },
            "languages": [{ "id": 1, "name": "English" }],
            "releaseGroup": "GRP",
            "downloadId": "ABC123",
            "customFormats": [],
            "customFormatScore": 0,
            "indexerFlags": 0,
            "rejections": [{ "reason": "Not an upgrade for existing movie file(s)", "type": "permanent" }]
        }])));

    let item = models::ManualImportReprocessResource {
        path: Some("/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv".to_string()),
        movie_id: Some(common::id(12)),
        download_id: Some("ABC123".to_string()),
        ..models::ManualImportReprocessResource::default()
    };
    let items = common::client(&server)
        .manual_import()
        .reprocess(vec![item])
        .await
        .unwrap();
    common::assert_query(&server, "POST", "/api/v3/manualimport", &[]);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].movie.as_ref().unwrap().id, Some(common::id(12)));
    let rejections = items[0].rejections.clone().unwrap();
    assert_eq!(rejections.len(), 1);
    assert_eq!(
        rejections[0].reason,
        Some("Not an upgrade for existing movie file(s)".to_string())
    );
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/manualimport",
            &Matching {
                body: Some(&serde_json::json!([{
                    "path": "/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv",
                    "movieId": 12,
                    "downloadId": "ABC123"
                }])),
                ..Matching::default()
            }
        ),
        1
    );
}
