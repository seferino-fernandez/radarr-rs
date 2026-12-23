use radarr_catalog::Operation;
use radarr_catalog::ops::filesystem;
use radarr_core::client::BrowseQuery;
use serde_json::json;

use crate::common::{self, sent};

#[tokio::test]
async fn browse_filesystem_sends_the_path_and_flags() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/filesystem",
        &json!({ "parent": "/", "directories": [{ "name": "movies" }], "files": [] }),
    );
    let query = BrowseQuery {
        path: Some("/data".to_owned()),
        include_files: Some(true),
        allow_folders_without_trailing_slashes: None,
    };

    let output = filesystem::Browse::handle(&client, query).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent(
            "GET",
            "/api/v3/filesystem",
            &[("path", "/data"), ("includeFiles", "true")]
        )]
    );
    assert_eq!(output.as_value()["directories"][0]["name"], "movies");
}
