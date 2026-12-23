use radarr_catalog::Operation;
use radarr_catalog::ops::custom_formats;
use serde_json::json;

use crate::common::{self, id, sent};

#[tokio::test]
async fn list_custom_formats_reads_every_format() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/customformat",
        &json!([{ "id": 1, "name": "x265" }]),
    );

    let output = custom_formats::List::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/customformat", &[])]
    );
    assert_eq!(output.as_value()[0]["name"], "x265");
}

#[tokio::test]
async fn delete_custom_format_deletes_it_and_reports_the_id() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/customformat/5");

    let output = custom_formats::Delete::handle(&client, id(5))
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/customformat/5", &[])]
    );
    assert_eq!(
        output.as_value(),
        &json!({ "operation": "delete", "customFormatIds": [5], "count": 1, "queued": false })
    );
}

#[tokio::test]
async fn get_custom_format_schema_reads_the_specification_templates() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/customformat/schema",
        &json!([{ "implementation": "ReleaseTitleSpecification" }]),
    );

    let output = custom_formats::Schema::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/customformat/schema", &[])]
    );
    assert_eq!(
        output.as_value()[0]["implementation"],
        "ReleaseTitleSpecification"
    );
}

#[tokio::test]
async fn bulk_delete_custom_formats_deletes_them_and_reports_the_ids() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/customformat/bulk");

    let output = custom_formats::BulkDelete::handle(&client, vec![id(1), id(2)])
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/customformat/bulk", &[])]
    );
    assert_eq!(common::body(&server, 0), json!({ "ids": [1, 2] }));
    assert_eq!(
        output.as_value(),
        &json!({ "operation": "bulk-delete", "customFormatIds": [1, 2], "count": 2, "queued": false })
    );
}
