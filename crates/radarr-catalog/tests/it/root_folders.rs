use radarr_catalog::Operation;
use radarr_catalog::ops::root_folders;
use serde_json::json;

use crate::common::{self, id, sent};

#[tokio::test]
async fn list_root_folders_reads_every_folder() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/rootfolder",
        &json!([{ "id": 1, "path": "/movies" }]),
    );

    let output = root_folders::List::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/rootfolder", &[])]
    );
    assert_eq!(output.as_value()[0]["path"], "/movies");
}

#[tokio::test]
async fn delete_root_folder_deletes_it_and_reports_the_id() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/rootfolder/2");

    let output = root_folders::Delete::handle(&client, id(2)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/rootfolder/2", &[])]
    );
    assert_eq!(output.as_value()["rootFolderIds"], json!([2]));
}
