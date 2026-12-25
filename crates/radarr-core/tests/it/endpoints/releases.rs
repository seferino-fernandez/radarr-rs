use std::assert_matches;

use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Error, Method};

#[tokio::test]
async fn release_search_sends_movie_id() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/release",
        Canned::json(&common::fixture("release_list/heat_2160p")),
    );

    let releases = client.releases().search(common::id(5)).await.unwrap();
    common::assert_query(&server, "GET", "/api/v3/release", &[("movieId", "5")]);
    assert_eq!(releases.len(), 1);
    assert_eq!(releases[0].indexer_id, Some(common::id(2)));
}

#[tokio::test]
async fn release_search_keeps_every_digit_of_a_decimal() {
    let (server, client) = common::server();
    let release = r#"{"ageHours":13576.425653205173,"futureScore":13576.425653205173}"#;
    server.respond(
        Method::GET,
        "/api/v3/release",
        Canned::status(200).text(format!("[{release}]")),
    );

    let releases = client.releases().search(common::id(5)).await.unwrap();

    assert_eq!(serde_json::to_string(&releases[0]).unwrap(), release);
}

#[tokio::test]
async fn release_search_types_history_grabbed_and_failed() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/release",
        Canned::json(&serde_json::json!([
            {
                "guid": "abc",
                "title": "Heat.1995.2160p",
                "indexerId": 2,
                "indexer": "Nyaa",
                "history": {"grabbed": "2026-06-25T18:30:00Z", "failed": null}
            }
        ])),
    );

    let releases = client.releases().search(common::id(5)).await.unwrap();
    common::assert_query(&server, "GET", "/api/v3/release", &[("movieId", "5")]);
    let release = &releases[0];
    let history = release.history.as_ref().unwrap();
    let grabbed = "2026-06-25T18:30:00Z".parse().unwrap();
    assert_eq!(history.grabbed, Some(grabbed));
    assert_eq!(history.failed, None);
    assert!(history.extra.is_empty());
    assert!(release.extra.get("history").is_none());
}

#[tokio::test]
async fn release_grab_posts_guid_and_indexer() {
    let (server, client) = common::server();
    let fixture =
        serde_json::json!({"guid":"abc","indexerId":2,"approved":false,"rejected":false,"size":0});
    let expected_body_1 = serde_json::json!({ "guid": "abc", "indexerId": 2 });
    server.respond(Method::POST, "/api/v3/release", Canned::json(&fixture));

    let result = client
        .releases()
        .grab("abc".to_string(), common::id(2))
        .await
        .unwrap();
    common::assert_decoded(&result, &fixture);
    common::assert_query(&server, "POST", "/api/v3/release", &[]);
    common::assert_body(&server, &Method::POST, "/api/v3/release", &expected_body_1);
}

#[tokio::test]
async fn release_grab_empty_body_is_decode_error() {
    let (server, client) = common::server();
    server.respond(Method::POST, "/api/v3/release", Canned::ok());
    let result = client
        .releases()
        .grab("abc".to_string(), common::id(2))
        .await;
    assert_matches!(result, Err(Error::Deserialization { .. }));
}
