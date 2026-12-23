use radarr_catalog::Operation;
use radarr_catalog::ops::releases::{self, GrabRelease};
use serde_json::json;

use crate::common::{self, id};
use crate::fixtures::fixture;

#[tokio::test]
async fn grabbing_a_release_returns_a_receipt_keyed_by_its_guid() {
    let (server, client) = common::start();
    let release = fixture("release/dune_rejected");
    let guid = release["guid"].as_str().unwrap_or_default().to_owned();
    common::ok(&server, "POST", "/api/v3/release", &release);
    let grab = GrabRelease {
        guid: guid.clone(),
        indexer_id: id(2),
    };

    let output = releases::Grab::handle(&client, grab).await.unwrap();

    assert_eq!(
        output.as_value(),
        &json!({ "operation": "grab", "releaseGuids": [guid], "count": 1, "queued": false })
    );
}
