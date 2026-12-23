use radarr_catalog::Operation;
use radarr_catalog::ops::release_profiles;
use serde_json::json;

use crate::common::{self, id, sent};

#[tokio::test]
async fn list_release_profiles_reads_every_profile() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/releaseprofile",
        &json!([{ "id": 1, "name": "No CAM" }]),
    );

    let output = release_profiles::List::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/releaseprofile", &[])]
    );
    assert_eq!(output.as_value()[0]["name"], "No CAM");
}

#[tokio::test]
async fn delete_release_profile_deletes_it_and_reports_the_id() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/releaseprofile/3");

    let output = release_profiles::Delete::handle(&client, id(3))
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/releaseprofile/3", &[])]
    );
    assert_eq!(
        output.as_value(),
        &json!({ "operation": "delete", "releaseProfileIds": [3], "count": 1, "queued": false })
    );
}
