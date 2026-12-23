use radarr_catalog::Operation;
use radarr_catalog::ops::quality_profiles;
use serde_json::json;

use crate::common::{self, id, sent};

#[tokio::test]
async fn list_quality_profiles_reads_every_profile() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/qualityprofile",
        &json!([{ "id": 1, "name": "HD" }]),
    );

    let output = quality_profiles::List::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/qualityprofile", &[])]
    );
    assert_eq!(output.as_value()[0]["name"], "HD");
}

#[tokio::test]
async fn get_quality_profile_reads_one_profile() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/qualityprofile/2",
        &json!({ "id": 2, "name": "4K" }),
    );

    let output = quality_profiles::Get::handle(&client, id(2)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/qualityprofile/2", &[])]
    );
    assert_eq!(output.as_value()["id"], 2);
}

#[tokio::test]
async fn delete_quality_profile_deletes_it_and_reports_the_id() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/qualityprofile/3");

    let output = quality_profiles::Delete::handle(&client, id(3))
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/qualityprofile/3", &[])]
    );
    assert_eq!(
        output.as_value(),
        &json!({ "operation": "delete", "qualityProfileIds": [3], "count": 1, "queued": false })
    );
}
