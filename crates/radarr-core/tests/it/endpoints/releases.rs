use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Error, Method, models};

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
    assert_ne!(
        common::sent_to(&server, &Method::GET, "/api/v3/release")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "movieId" && value == "5"))
            .count(),
        0,
        "GET /api/v3/release"
    );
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
    assert_ne!(
        common::sent_to(&server, &Method::GET, "/api/v3/release")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "movieId" && value == "5"))
            .count(),
        0,
        "GET /api/v3/release"
    );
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
    assert_eq!(
        result,
        serde_json::from_value::<models::ReleaseResource>(fixture).unwrap()
    );
    common::assert_query(&server, "POST", "/api/v3/release", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::POST, "/api/v3/release")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "POST /api/v3/release"
    );
}

#[tokio::test]
async fn release_grab_empty_body_is_decode_error() {
    let (server, client) = common::server();
    server.respond(Method::POST, "/api/v3/release", Canned::ok());
    let result = client
        .releases()
        .grab("abc".to_string(), common::id(2))
        .await;
    assert!(
        matches!(result, Err(Error::Deserialization { .. })),
        "{result:?}"
    );
}
