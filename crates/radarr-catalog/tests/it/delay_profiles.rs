use radarr_catalog::Operation;
use radarr_catalog::ops::delay_profiles;
use serde_json::json;

use crate::common::{self, id, sent};

#[tokio::test]
async fn list_delay_profiles_reads_every_profile() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/delayprofile",
        &json!([{ "id": 1, "order": 1 }]),
    );

    let output = delay_profiles::List::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/delayprofile", &[])]
    );
    assert_eq!(output.as_value()[0]["order"], 1);
}

#[tokio::test]
async fn delete_delay_profile_deletes_it_and_reports_the_id() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/delayprofile/3");

    let output = delay_profiles::Delete::handle(&client, id(3))
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/delayprofile/3", &[])]
    );
    assert_eq!(
        output.as_value(),
        &json!({ "operation": "delete", "delayProfileIds": [3], "count": 1, "queued": false })
    );
}

#[tokio::test]
async fn reorder_delay_profile_puts_the_profile_after_another() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "PUT",
        "/api/v3/delayprofile/reorder/3",
        &json!([{ "id": 2 }, { "id": 3 }]),
    );

    let output = delay_profiles::Reorder::handle(&client, (id(3), Some(id(2))))
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent(
            "PUT",
            "/api/v3/delayprofile/reorder/3",
            &[("after", "2")]
        )]
    );
    assert_eq!(output.as_value()[1]["id"], 3);
}

#[tokio::test]
async fn reorder_delay_profile_without_after_moves_it_to_the_top() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "PUT",
        "/api/v3/delayprofile/reorder/3",
        &json!([{ "id": 3 }]),
    );

    delay_profiles::Reorder::handle(&client, (id(3), None))
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("PUT", "/api/v3/delayprofile/reorder/3", &[])]
    );
}
