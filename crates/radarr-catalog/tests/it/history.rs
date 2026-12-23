use radarr_catalog::Operation;
use radarr_catalog::ops::history::{self, ListHistory};
use serde_json::json;

use crate::common::{self, id, page, sent};
use crate::fixtures::fixture;

#[tokio::test]
async fn history_without_paging_returns_every_record() {
    let (server, client) = common::start();
    let records = fixture("history_list/three_for_movie");
    common::ok(&server, "GET", "/api/v3/history/movie", &records);
    let params = ListHistory {
        movie_id: Some(id(7)),
        paging: radarr_core::client::Paging::default(),
        ..ListHistory::default()
    };

    let output = history::List::handle(&client, params).await.unwrap();

    assert_eq!(output.as_value(), &json!({"items": records, "count": 3}));
}

#[tokio::test]
async fn list_history_for_a_movie_reads_its_history_and_cuts_the_page() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/history/movie",
        &json!([{ "id": 1 }, { "id": 2 }]),
    );
    let params = ListHistory {
        movie_id: Some(id(7)),
        paging: page(1, 1),
        ..ListHistory::default()
    };

    let output = history::List::handle(&client, params).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/history/movie", &[("movieId", "7")])]
    );
    assert_eq!(output.as_value()["items"], json!([{ "id": 1 }]));
    assert_eq!(output.as_value()["total_records"], 2);
}

#[tokio::test]
async fn list_history_for_a_movie_refuses_a_download_filter() {
    let (server, client) = common::start();
    let params = ListHistory {
        movie_id: Some(id(7)),
        download_id: Some("abc".to_owned()),
        ..ListHistory::default()
    };

    history::List::handle(&client, params).await.unwrap_err();

    assert_eq!(common::received(&server), []);
}

#[tokio::test]
async fn retry_history_item_marks_the_grab_failed() {
    let (server, client) = common::start();
    common::empty(&server, "POST", "/api/v3/history/failed/3");

    let output = history::Retry::handle(&client, id(3)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("POST", "/api/v3/history/failed/3", &[])]
    );
    assert_eq!(output.as_value()["historyIds"], json!([3]));
}
