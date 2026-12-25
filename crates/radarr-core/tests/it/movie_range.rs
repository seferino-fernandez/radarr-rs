//! Reading part of the library with [`Movies::list_range`](radarr_core::client::Movies::list_range).

use std::assert_matches;
use std::ops::Range;

use radarr_core::client::{MovieListQuery, MovieRange};
use radarr_core::testing::Canned;
use radarr_core::{Error, Method, Result};
use serde_json::json;

use crate::common;

const ROUTE: &str = "/api/v3/movie";

/// The `range` of a library Radarr answers with `reply`.
async fn list_range(reply: Canned, range: Range<usize>) -> Result<MovieRange> {
    let (server, client) = common::server();
    server.respond(Method::GET, ROUTE, reply);
    client
        .movies()
        .list_range(MovieListQuery::default(), range)
        .await
}

#[tokio::test]
async fn a_range_holds_the_movies_at_its_positions_and_the_total() {
    let library = common::fixture("movie_list/three_minimal");
    for (range, ids) in [
        (0..1, vec![1]),
        (1..3, vec![2, 3]),
        (2..9, vec![3]),
        (0..usize::MAX, vec![1, 2, 3]),
        (1..1, vec![]),
        (3..5, vec![]),
        (usize::MAX..usize::MAX, vec![]),
    ] {
        let read = list_range(Canned::json(&library), range.clone())
            .await
            .unwrap();
        let read_ids: Vec<i32> = read
            .records
            .iter()
            .map(|movie| movie.id.unwrap().get())
            .collect();
        assert_eq!(read_ids, ids, "{range:?}");
        assert_eq!(read.total_records, 3, "{range:?}");
    }
}

#[tokio::test]
async fn a_range_read_sends_every_filter() {
    let (server, client) = common::server();
    server.respond(Method::GET, ROUTE, Canned::json(&json!([])));
    let query = MovieListQuery {
        tmdb_id: Some(common::id(603)),
        exclude_local_covers: Some(true),
        language_id: Some(1),
    };

    let read = client.movies().list_range(query, 0..25).await.unwrap();

    assert_eq!((read.records.len(), read.total_records), (0, 0));
    common::assert_query(
        &server,
        "GET",
        ROUTE,
        &[
            ("tmdbId", "603"),
            ("excludeLocalCovers", "true"),
            ("languageId", "1"),
        ],
    );
}

#[tokio::test]
async fn only_a_movie_inside_the_range_has_to_decode() {
    let library = json!([{ "id": 1 }, { "id": "two" }]);

    let first = list_range(Canned::json(&library), 0..1).await.unwrap();
    assert_eq!((first.records.len(), first.total_records), (1, 2));

    let err = list_range(Canned::json(&library), 0..2).await.unwrap_err();
    assert_matches!(err, Error::Deserialization { .. });

    let bad_byte = Canned::ok().body(&b"[{\"id\":1},{\"title\":\"\xff\"}]"[..]);
    let beside_it = list_range(bad_byte, 0..1).await.unwrap();
    assert_eq!((beside_it.records.len(), beside_it.total_records), (1, 2));
}

#[tokio::test]
async fn a_body_that_is_not_a_whole_list_is_a_decode_error() {
    for (body, cause) in [
        ("", "EOF while parsing a value"),
        ("[{\"id\": 1}, ", "EOF while parsing"),
        ("[] []", "trailing characters"),
        ("{}", "invalid type: map, expected a sequence"),
    ] {
        let err = list_range(Canned::ok().text(body), 0..1).await.unwrap_err();
        let Error::Deserialization { endpoint, source } = err else {
            panic!("{body:?}: unexpected error: {err:?}");
        };
        assert_eq!(endpoint, ROUTE);
        assert!(source.to_string().contains(cause), "{body:?}: {source}");
    }
}
