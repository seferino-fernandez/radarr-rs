use radarr_catalog::Operation;
use radarr_catalog::ops::exclusions::{self, ListExclusions};
use serde_json::json;

use crate::common::{self, id, page, sent};

#[tokio::test]
async fn list_exclusions_reads_one_page() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/exclusions/paged",
        &json!({ "page": 2, "pageSize": 10, "totalRecords": 11, "records": [{ "id": 4 }] }),
    );
    let params = ListExclusions {
        all: false,
        paging: page(2, 10),
    };

    let output = exclusions::List::handle(&client, params).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent(
            "GET",
            "/api/v3/exclusions/paged",
            &[("page", "2"), ("pageSize", "10")]
        )]
    );
    assert_eq!(output.as_value()["total_records"], 11);
}

#[tokio::test]
async fn list_all_exclusions_reads_them_unpaged() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/exclusions",
        &json!([{ "id": 4 }, { "id": 5 }]),
    );
    let params = ListExclusions {
        all: true,
        paging: page(2, 10),
    };

    let output = exclusions::List::handle(&client, params).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/exclusions", &[])]
    );
    assert_eq!(output.as_value()["count"], 2);
}

#[tokio::test]
async fn delete_exclusion_deletes_it_and_reports_the_id() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/exclusions/4");

    let output = exclusions::Delete::handle(&client, id(4)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/exclusions/4", &[])]
    );
    assert_eq!(
        output.as_value(),
        &json!({ "operation": "delete", "exclusionIds": [4], "count": 1, "queued": false })
    );
}

#[tokio::test]
async fn bulk_delete_exclusions_sends_the_ids() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/exclusions/bulk");

    let output = exclusions::BulkDelete::handle(&client, vec![id(4), id(5)])
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/exclusions/bulk", &[])]
    );
    assert_eq!(common::body(&server, 0), json!({ "ids": [4, 5] }));
    assert_eq!(output.as_value()["exclusionIds"], json!([4, 5]));
}

#[tokio::test]
async fn bulk_delete_exclusions_without_ids_sends_nothing() {
    let (server, client) = common::start();

    exclusions::BulkDelete::handle(&client, Vec::new())
        .await
        .unwrap_err();

    assert_eq!(common::received(&server), []);
}
