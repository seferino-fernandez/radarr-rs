use radarr_catalog::Operation;
use radarr_catalog::ops::queue::{self, ListQueue, RemoveQueueItems};
use radarr_core::client::{QueueQuery, QueueRemoval};
use serde_json::json;

use crate::common::{self, id, page, sent};
use crate::fixtures::fixture;

#[tokio::test]
async fn list_queue_sends_the_page_and_filters() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/queue",
        &json!({ "page": 1, "pageSize": 25, "totalRecords": 1, "records": [{ "id": 4 }] }),
    );
    let params = ListQueue {
        query: QueueQuery {
            movie_ids: vec![id(7)],
            ..QueueQuery::default()
        },
        paging: page(1, 25),
    };

    let output = queue::List::handle(&client, params).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent(
            "GET",
            "/api/v3/queue",
            &[("page", "1"), ("pageSize", "25"), ("movieIds", "7")]
        )]
    );
    assert_eq!(output["total_records"], 1);
}

#[tokio::test]
async fn a_queue_page_keeps_its_sort_and_the_fields_the_client_does_not_model() {
    let (server, client) = common::start();
    let mut body = fixture("queue_page/empty");
    body["futureField"] = json!({ "nested": [1, null] });
    common::ok(&server, "GET", "/api/v3/queue", &body);
    let params = ListQueue {
        query: QueueQuery::default(),
        paging: page(1, 10),
    };

    let output = queue::List::handle(&client, params).await.unwrap();

    assert_eq!(
        serde_json::to_value(output).unwrap(),
        json!({
            "items": [],
            "count": 0,
            "page": 1,
            "page_size": 10,
            "total_records": 0,
            "sort_key": "timeleft",
            "sort_direction": "ascending",
            "extra": { "futureField": { "nested": [1, null] } },
        })
    );
}

fn removal() -> QueueRemoval {
    QueueRemoval {
        remove_from_client: true,
        blocklist: true,
        skip_redownload: false,
        change_category: None,
    }
}

const REMOVAL_QUERY: &[(&str, &str)] = &[
    ("removeFromClient", "true"),
    ("blocklist", "true"),
    ("skipRedownload", "false"),
];

#[tokio::test]
async fn removing_one_queue_item_deletes_it_by_id() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/queue/4");
    let remove = RemoveQueueItems {
        ids: vec![id(4)],
        removal: removal(),
    };

    queue::Delete::handle(&client, remove).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/queue/4", REMOVAL_QUERY)]
    );
}

#[tokio::test]
async fn removing_several_queue_items_deletes_them_in_bulk() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/queue/bulk");
    let remove = RemoveQueueItems {
        ids: vec![id(4), id(5)],
        removal: removal(),
    };

    let output = queue::Delete::handle(&client, remove).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/queue/bulk", REMOVAL_QUERY)]
    );
    assert_eq!(common::body(&server, 0), json!({ "ids": [4, 5] }));
    assert_eq!(output["queueItemIds"], json!([4, 5]));
}

#[tokio::test]
async fn removing_no_queue_items_sends_nothing() {
    let (server, client) = common::start();
    let remove = RemoveQueueItems {
        ids: Vec::new(),
        removal: removal(),
    };

    queue::Delete::handle(&client, remove).await.unwrap_err();

    assert_eq!(common::received(&server), []);
}

#[tokio::test]
async fn grabbing_one_queue_item_posts_its_id() {
    let (server, client) = common::start();
    common::empty(&server, "POST", "/api/v3/queue/grab/4");

    queue::Grab::handle(&client, vec![id(4)]).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("POST", "/api/v3/queue/grab/4", &[])]
    );
}

#[tokio::test]
async fn grabbing_no_queue_items_sends_nothing() {
    let (server, client) = common::start();

    queue::Grab::handle(&client, Vec::new()).await.unwrap_err();

    assert_eq!(common::received(&server), []);
}
