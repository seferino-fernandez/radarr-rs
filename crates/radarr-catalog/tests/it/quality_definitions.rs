use radarr_catalog::Operation;
use radarr_catalog::ops::quality_definitions;
use serde_json::json;

use crate::common::{self, sent};

#[tokio::test]
async fn list_quality_definitions_reads_every_definition() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/qualitydefinition",
        &json!([{ "id": 1, "title": "SDTV" }]),
    );

    let output = quality_definitions::List::handle(&client, ())
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/qualitydefinition", &[])]
    );
    assert_eq!(output.as_value()[0]["title"], "SDTV");
}

#[tokio::test]
async fn get_quality_definition_limits_reads_the_size_bounds() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/qualitydefinition/limits",
        &json!({ "min": 0, "max": 2000 }),
    );

    let output = quality_definitions::Limits::handle(&client, ())
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/qualitydefinition/limits", &[])]
    );
    assert_eq!(output.as_value()["max"], 2000);
}

#[tokio::test]
async fn bulk_update_quality_definitions_puts_the_array() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "PUT",
        "/api/v3/qualitydefinition/update",
        &json!([{ "id": 1 }, { "id": 2 }]),
    );
    let definitions =
        serde_json::from_value(json!([{ "id": 1, "minSize": 1.0 }, { "id": 2 }])).unwrap();

    let output = quality_definitions::BulkUpdate::handle(&client, definitions)
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("PUT", "/api/v3/qualitydefinition/update", &[])]
    );
    assert_eq!(
        common::body(&server, 0),
        json!([{ "id": 1, "minSize": 1.0 }, { "id": 2 }])
    );
    assert_eq!(output.as_value()[1]["id"], 2);
}
