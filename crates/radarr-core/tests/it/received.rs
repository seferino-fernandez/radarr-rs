//! The JSON kept beside every decoded value: [`Received`].

use std::assert_matches;

use radarr_core::client::{MovieListQuery, Paging};
use radarr_core::models::{MovieResource, TagResource};
use radarr_core::testing::Canned;
use radarr_core::{Error, Method, Received};

use crate::common;

/// A movie whose model drops or rewrites something in every field: the
/// `null`, the ids of 0, the spelling of the number and the date, an unknown
/// key, and the spaces.
const MOVIE: &str = r#"{ "id": 7, "title": null, "movieFileId": 0, "sizeOnDisk": 79,
  "popularity": 8.50, "added": "2026-01-01T02:00:00+02:00", "futureKey": null }"#;

#[tokio::test]
async fn one_value_keeps_the_text_radarr_sent() {
    let (server, client) = common::server();
    server.respond(Method::GET, "/api/v3/movie/7", Canned::ok().text(MOVIE));

    let movie = client.movies().get(common::id(7)).await.unwrap();

    assert_eq!(movie.json(), MOVIE);
    assert_eq!(movie.id, Some(common::id(7)));
    assert_eq!(movie.movie_file_id, None);
    assert_eq!(movie.into_inner().title, None);
}

#[tokio::test]
async fn every_item_of_a_list_keeps_its_own_text() {
    let body = format!("[{{\"id\":0}}, {MOVIE} ]");
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/movie",
        Canned::ok().text(body.as_str()),
    );

    let all = client
        .movies()
        .list(MovieListQuery::default())
        .await
        .unwrap();
    let texts: Vec<&str> = all.iter().map(Received::json).collect();
    assert_eq!(texts, [r#"{"id":0}"#, MOVIE]);

    let second = client
        .movies()
        .list_range(MovieListQuery::default(), 1..5)
        .await
        .unwrap();
    let on_the_page: Vec<&str> = second.records.iter().map(Received::json).collect();
    assert_eq!(on_the_page, [MOVIE]);
}

#[tokio::test]
async fn a_page_keeps_the_text_of_the_whole_page() {
    let body = r#"{"page":1,"sortKey":null,"records":[{"id":31,"tmdbId":0}],"futureKey":0}"#;
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/exclusions/paged",
        Canned::ok().text(body),
    );

    let page = client.exclusions().page(Paging::default()).await.unwrap();

    assert_eq!(page.json(), body);
    assert_eq!(page.records.len(), 1);
}

#[tokio::test]
async fn a_received_value_serializes_and_sends_as_radarr_sent_it() {
    let (server, client) = common::server();
    server.respond(Method::GET, "/api/v3/movie/7", Canned::ok().text(MOVIE));
    server.respond(Method::PUT, "/api/v3/movie/7", Canned::ok());
    let movie = client.movies().get(common::id(7)).await.unwrap();

    assert_eq!(serde_json::to_string(&movie).unwrap(), MOVIE);
    client
        .request(Method::PUT, ["api", "v3", "movie", "7"])
        .json(&movie)
        .send_empty()
        .await
        .unwrap();

    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/movie/7",
        &serde_json::from_str(MOVIE).unwrap(),
    );
}

#[tokio::test]
async fn a_raw_request_can_ask_for_the_json_too() {
    let (server, client) = common::server();
    server.respond(Method::GET, "/api/v3/movie/7", Canned::ok().text(MOVIE));

    let movie: Received<MovieResource> = client
        .request(Method::GET, ["api", "v3", "movie", "7"])
        .send()
        .await
        .unwrap();

    assert_eq!(movie.json(), MOVIE);
}

#[tokio::test]
async fn a_value_that_does_not_fit_is_named_by_its_place_in_the_body() {
    let body = r#"[{"id":1},{"id":"hunter2"}]"#;
    let (server, client) = common::server();
    server.respond(Method::GET, "/api/v3/tag", Canned::ok().text(body));

    let error = client.tags().list().await.unwrap_err();
    assert_matches!(&error, Error::Deserialization { source, .. }
        if source.to_string() == "invalid type: string, expected i32 at line 1 column 25");

    let own_request = client
        .request(Method::GET, ["api", "v3", "tag"])
        .send::<Vec<Received<TagResource>>>()
        .await
        .unwrap_err();
    assert_matches!(&own_request, Error::Deserialization { source, .. }
        if source.to_string().starts_with("invalid type: string, expected i32 at line 1 column "));
}

#[test]
fn debug_shows_the_value_and_not_the_text() {
    let tag: Received<TagResource> = serde_json::from_str(r#"{"id":0,"label":"4k"}"#).unwrap();
    assert_eq!(format!("{tag:?}"), format!("{:?}", *tag));
}
