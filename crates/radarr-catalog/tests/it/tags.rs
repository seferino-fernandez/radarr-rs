use radarr_catalog::Operation;
use radarr_catalog::ops::tags;
use serde_json::json;

use crate::common::{self, id, sent};

#[tokio::test]
async fn list_tags_reads_every_tag() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/tag",
        &json!([{ "id": 1, "label": "4k" }]),
    );

    let output = tags::List::handle(&client, ()).await.unwrap();

    assert_eq!(common::received(&server), [sent("GET", "/api/v3/tag", &[])]);
    assert_eq!(output.as_value()[0]["label"], "4k");
}

#[tokio::test]
async fn get_tag_reads_one_tag() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/tag/3",
        &json!({ "id": 3, "label": "4k" }),
    );

    let output = tags::Get::handle(&client, id(3)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/tag/3", &[])]
    );
    assert_eq!(output.as_value()["id"], 3);
}

#[tokio::test]
async fn delete_tag_deletes_it_and_reports_the_id() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/tag/4");

    let output = tags::Delete::handle(&client, id(4)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/tag/4", &[])]
    );
    assert_eq!(
        output.as_value(),
        &json!({ "operation": "delete", "tagIds": [4], "count": 1, "queued": false })
    );
}
