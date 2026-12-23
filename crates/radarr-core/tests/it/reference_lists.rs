//! Request and decoding contracts for Radarr's reference lists.
use crate::common;
use radarr_core::Method;
use radarr_core::models;
use radarr_core::testing::{Canned, InMemory};
use serde_json::json;

#[tokio::test]
async fn languages_preserve_the_full_response_and_order() {
    let (server, client) = common::server();
    let body = json!([{"id": 2, "name": "French", "nameLower": "french"}, {"id": 1, "name": "English", "nameLower": "english"}]);
    server.respond(
        Method::GET,
        "/api/v3/language",
        Canned::status(200).with_json(&body),
    );
    let actual = client.languages().list().await.unwrap();
    let expected: Vec<models::LanguageResource> = serde_json::from_value(body).unwrap();
    assert_eq!(actual, expected);
    common::assert_query(&server, "GET", "/api/v3/language", &[]);
    common::assert_count(&server, &Method::GET, "/api/v3/language", 1);
}

#[tokio::test]
async fn indexer_flags_preserve_the_full_response_and_order() {
    let server = InMemory::new();
    let body = json!([{"id": 2, "name": "Halfleech", "nameLower": "halfleech"}, {"id": 1, "name": "Freeleech", "nameLower": "freeleech"}]);
    server.respond(
        Method::GET,
        "/api/v3/indexerflag",
        Canned::status(200).with_json(&body),
    );
    let actual = common::client(&server)
        .indexer_flags()
        .list()
        .await
        .unwrap();
    let expected: Vec<models::IndexerFlagResource> = serde_json::from_value(body).unwrap();
    assert_eq!(actual, expected);
    common::assert_query(&server, "GET", "/api/v3/indexerflag", &[]);
    common::assert_count(&server, &Method::GET, "/api/v3/indexerflag", 1);
}
