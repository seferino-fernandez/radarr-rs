use radarr_catalog::Operation;
use radarr_catalog::ops::blocklist::{self, ListBlocklist};
use serde_json::json;

use crate::common::{self, id, page, sent};
use crate::fixtures::fixture;

#[tokio::test]
async fn blocklist_without_paging_returns_every_record() {
    let (server, client) = common::start();
    let records = fixture("blocklist_list/three_for_movie");
    common::ok(&server, "GET", "/api/v3/blocklist/movie", &records);
    let params = ListBlocklist {
        movie_id: Some(id(7)),
        paging: radarr_core::client::Paging::default(),
    };

    let output = blocklist::List::handle(&client, params).await.unwrap();

    assert_eq!(output.as_value(), &json!({"items": records, "count": 3}));
}

#[tokio::test]
async fn list_blocklist_reads_a_page_newest_first() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/blocklist",
        &json!({ "page": 2, "pageSize": 10, "totalRecords": 11, "records": [{ "id": 1 }] }),
    );
    let params = ListBlocklist {
        movie_id: None,
        paging: page(2, 10),
    };

    let output = blocklist::List::handle(&client, params).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent(
            "GET",
            "/api/v3/blocklist",
            &[
                ("page", "2"),
                ("pageSize", "10"),
                ("sortKey", "date"),
                ("sortDirection", "descending"),
            ]
        )]
    );
    assert_eq!(output.as_value()["total_records"], 11);
}

#[tokio::test]
async fn list_blocklist_for_a_movie_reads_its_entries() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/blocklist/movie",
        &json!([{ "id": 1 }]),
    );
    let params = ListBlocklist {
        movie_id: Some(id(7)),
        paging: page(1, 25),
    };

    blocklist::List::handle(&client, params).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/blocklist/movie", &[("movieId", "7")])]
    );
}

#[tokio::test]
async fn clear_blocklist_reads_every_entry_then_deletes_them_in_bulk() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/blocklist",
        &json!({ "totalRecords": 2, "records": [{ "id": 1 }, { "id": 2 }] }),
    );
    common::empty(&server, "DELETE", "/api/v3/blocklist/bulk");

    let output = blocklist::Clear::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [
            sent(
                "GET",
                "/api/v3/blocklist",
                &[("page", "1"), ("pageSize", "250")]
            ),
            sent("DELETE", "/api/v3/blocklist/bulk", &[]),
        ]
    );
    assert_eq!(
        output.as_value(),
        &json!({ "operation": "clear", "count": 2, "queued": false })
    );
}
