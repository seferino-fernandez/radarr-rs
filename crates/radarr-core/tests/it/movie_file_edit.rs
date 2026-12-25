//! Offline integration tests for [`MovieFiles::update`], [`MovieFiles::bulk_edit`]
//! and [`MovieFiles::bulk_delete`] against an in-memory Radarr.
//!
//! [`MovieFiles::update`]: radarr_core::client::MovieFiles::update
//! [`MovieFiles::bulk_edit`]: radarr_core::client::MovieFiles::bulk_edit
//! [`MovieFiles::bulk_delete`]: radarr_core::client::MovieFiles::bulk_delete

use crate::common;

use radarr_core::Method;
use radarr_core::testing::{Canned, InMemory};
use radarr_core::{Error, models};

/// A `MovieFileResource` as Radarr returns it from `GET /moviefile`.
fn movie_file(id: i32, movie_id: i32, relative_path: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "movieId": movie_id,
        "relativePath": relative_path,
        "path": format!("/movies/Movie {movie_id}/{relative_path}"),
        "size": 8_563_801_324_i64,
        "dateAdded": "2026-10-01T12:00:00Z",
        "sceneName": "Movie.2024.1080p.WEB-DL.DDP5.1.H.264-NTb",
        "releaseGroup": "NTb",
        "edition": "",
        "languages": [{"id": 1, "name": "English"}],
        "quality": {
            "quality": {
                "id": 3,
                "name": "WEBDL-1080p",
                "source": "webdl",
                "resolution": 1080,
                "modifier": "none"
            },
            "revision": {"version": 1, "real": 0, "isRepack": false}
        },
        "customFormats": [],
        "customFormatScore": 0,
        "indexerFlags": 0,
        "originalFilePath": format!("Movie.2024.1080p.WEB-DL.DDP5.1.H.264-NTb/{relative_path}"),
        "qualityCutoffNotMet": false
    })
}

/// Queues responses for every movie-file write and lookup, which validation
/// that fails before any request must never use.
fn mount_unreachable(server: &InMemory) {
    for (method, route) in [
        (Method::PUT, "/api/v3/moviefile/bulk"),
        (Method::DELETE, "/api/v3/moviefile/bulk"),
        (Method::GET, "/api/v3/moviefile"),
    ] {
        server.respond(method, route, Canned::json(&serde_json::json!([])));
    }
    server.respond(Method::PUT, "/api/v3/moviefile/101", Canned::status(202));
}

/// Queues the answer to the next `GET /moviefile?movieFileIds=...` lookup.
fn mount_lookup(server: &InMemory, files: &serde_json::Value) {
    server.respond(Method::GET, "/api/v3/moviefile", Canned::json(&files));
}

/// Queues the answer to the next `DELETE /moviefile/bulk`.
fn mount_bulk_delete(server: &InMemory, status: u16) {
    server.respond(
        Method::DELETE,
        "/api/v3/moviefile/bulk",
        Canned::status(status),
    );
}

/// Asserts the lookups sent exactly the `chunks` of ids, in order, each id
/// as its own repeated `movieFileIds` query parameter and no other pair.
fn assert_lookups(server: &InMemory, chunks: &[&[i32]]) {
    let lookups = common::sent_to(server, &Method::GET, "/api/v3/moviefile");
    let actual: Vec<Vec<(String, String)>> = lookups
        .iter()
        .map(|request| request.query().to_vec())
        .collect();
    let expected: Vec<Vec<(String, String)>> = chunks
        .iter()
        .map(|chunk| {
            chunk
                .iter()
                .map(|id| ("movieFileIds".to_owned(), id.to_string()))
                .collect()
        })
        .collect();
    assert_eq!(actual, expected);
}

/// Asserts the bulk deletes sent exactly one `{"movieFileIds": ids}` body
/// per group, in order, and nothing else.
fn assert_deletes(server: &InMemory, groups: &[&[i32]]) {
    let bodies: Vec<serde_json::Value> =
        common::sent_to(server, &Method::DELETE, "/api/v3/moviefile/bulk")
            .iter()
            .map(|request| request.body().cloned().unwrap_or_default())
            .collect();
    let expected: Vec<serde_json::Value> = groups
        .iter()
        .map(|ids| serde_json::json!({"movieFileIds": ids}))
        .collect();
    assert_eq!(bodies, expected);
}

fn assert_bad_request(error: &Error, field: &str, expected: &str) {
    assert!(
        matches!(error, Error::InvalidInput { message, .. } if message == expected),
        "expected Error::InvalidInput {expected:?}, got {error:?}"
    );
    assert_eq!(
        error.to_string(),
        format!("invalid input for {field}: {expected}")
    );
}

#[tokio::test]
async fn update_puts_to_the_body_id_and_parses_the_202() {
    let server = InMemory::new();
    let mut updated = movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv");
    updated["releaseGroup"] = serde_json::json!("FLUX");
    updated["edition"] = serde_json::json!("Director's Cut");
    updated["indexerFlags"] = serde_json::json!(8);
    let mut file: models::MovieFileResource =
        serde_json::from_value(movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv")).unwrap();
    file.release_group = Some("FLUX".to_owned());
    file.edition = Some("Director's Cut".to_owned());
    server.respond(
        Method::PUT,
        "/api/v3/moviefile/101",
        Canned::status(202).with_json(&updated),
    );

    let result = common::client(&server)
        .movie_files()
        .update(common::id(101), file.clone())
        .await
        .unwrap();

    assert_eq!(result.id, Some(common::id(101)));
    assert_eq!(result.movie_id, Some(common::id(1)));
    assert_eq!(result.release_group, Some("FLUX".to_owned()));
    assert_eq!(result.edition, Some("Director's Cut".to_owned()));
    assert_eq!(
        result,
        serde_json::from_value::<models::MovieFileResource>(updated).unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/moviefile/101", &[]);
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/moviefile/101",
        &serde_json::to_value(&file).unwrap(),
    );
    common::assert_count(&server, &Method::PUT, "/api/v3/moviefile/101", 1);
}

#[tokio::test]
async fn update_puts_the_route_id_in_the_body() {
    let server = InMemory::new();
    let stored = movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv");
    server.respond(
        Method::PUT,
        "/api/v3/moviefile/101",
        Canned::status(202).with_json(&stored),
    );

    let mut file: models::MovieFileResource = serde_json::from_value(stored.clone()).unwrap();
    file.id = None;
    common::client(&server)
        .movie_files()
        .update(common::id(101), file)
        .await
        .unwrap();
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/moviefile/101",
        &stored.clone(),
    );
    common::assert_count(&server, &Method::PUT, "/api/v3/moviefile/101", 1);
}

#[tokio::test]
async fn bulk_update_puts_the_array_and_returns_the_parsed_array() {
    let server = InMemory::new();
    let response = serde_json::json!([
        movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv"),
        movie_file(205, 2, "Other (2023) WEBDL-1080p.mkv")
    ]);
    server.respond(
        Method::PUT,
        "/api/v3/moviefile/bulk",
        Canned::status(200).with_json(&response),
    );

    let sparse = |id| models::MovieFileResource {
        id: Some(id),
        release_group: Some("FLUX".to_owned()),
        ..models::MovieFileResource::default()
    };
    let updated = common::client(&server)
        .movie_files()
        .bulk_edit(vec![sparse(common::id(101)), sparse(common::id(205))])
        .await
        .unwrap();

    let ids: Vec<_> = updated.iter().map(|file| file.id.map(i32::from)).collect();
    assert_eq!(ids, [Some(101), Some(205)]);
    let movies: Vec<_> = updated
        .iter()
        .map(|file| file.movie_id.map(i32::from))
        .collect();
    assert_eq!(movies, [Some(1), Some(2)]);
    assert_eq!(
        updated,
        serde_json::from_value::<Vec<models::MovieFileResource>>(response).unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/moviefile/bulk", &[]);
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/moviefile/bulk",
        &serde_json::json!([
            {"id": 101, "releaseGroup": "FLUX"},
            {"id": 205, "releaseGroup": "FLUX"}
        ]),
    );
    common::assert_count(&server, &Method::PUT, "/api/v3/moviefile/bulk", 1);
}

#[tokio::test]
async fn bulk_update_with_an_empty_array_fails_before_any_request() {
    let server = InMemory::new();
    mount_unreachable(&server);

    let error = common::client(&server)
        .movie_files()
        .bulk_edit(Vec::new())
        .await
        .unwrap_err();

    assert_bad_request(
        &error,
        "files",
        "movie file bulk update needs at least one movie file",
    );
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn bulk_delete_of_one_movie_sends_one_lookup_and_one_delete_of_only_the_ids() {
    let server = InMemory::new();
    mount_lookup(
        &server,
        &serde_json::json!([
            movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv"),
            movie_file(102, 1, "Movie (2024) Bluray-2160p.mkv")
        ]),
    );
    mount_bulk_delete(&server, 200);
    let deleted = common::client(&server)
        .movie_files()
        .bulk_delete(vec![common::id(101), common::id(102)])
        .await
        .unwrap();
    assert_eq!(raw(&deleted), [101, 102]);
    common::assert_query(
        &server,
        "GET",
        "/api/v3/moviefile",
        &[("movieFileIds", "101"), ("movieFileIds", "102")],
    );
    common::assert_query(&server, "DELETE", "/api/v3/moviefile/bulk", &[]);
    assert_lookups(&server, &[&[101, 102]]);
    assert_deletes(&server, &[&[101, 102]]);
}

#[tokio::test]
async fn bulk_delete_across_two_movies_sends_one_delete_per_movie() {
    let server = InMemory::new();
    mount_lookup(
        &server,
        &serde_json::json!([
            movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv"),
            movie_file(102, 1, "Movie (2024) Bluray-2160p.mkv"),
            movie_file(205, 2, "Other (2023) WEBDL-1080p.mkv")
        ]),
    );
    mount_bulk_delete(&server, 200);
    mount_bulk_delete(&server, 200);
    let deleted = common::client(&server)
        .movie_files()
        .bulk_delete(vec![common::id(101), common::id(205), common::id(102)])
        .await
        .unwrap();

    let deletes: Vec<serde_json::Value> = server
        .requests()
        .iter()
        .filter(|request| request.method() == Method::DELETE)
        .map(|request| request.body().cloned().unwrap())
        .collect();
    assert_eq!(
        deletes,
        [
            serde_json::json!({"movieFileIds": [101, 102]}),
            serde_json::json!({"movieFileIds": [205]})
        ],
        "groups follow each movie's first appearance"
    );
    assert_eq!(raw(&deleted), [101, 102, 205]);
    common::assert_query(
        &server,
        "GET",
        "/api/v3/moviefile",
        &[
            ("movieFileIds", "101"),
            ("movieFileIds", "205"),
            ("movieFileIds", "102"),
        ],
    );
    common::assert_query(&server, "DELETE", "/api/v3/moviefile/bulk", &[]);
    assert_lookups(&server, &[&[101, 205, 102]]);
    assert_deletes(&server, &[&[101, 102], &[205]]);
}

#[tokio::test]
async fn bulk_delete_ids_the_lookup_did_not_return_join_the_first_group() {
    let server = InMemory::new();
    mount_lookup(
        &server,
        &serde_json::json!([
            movie_file(205, 2, "Other (2023) WEBDL-1080p.mkv"),
            movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv")
        ]),
    );
    mount_bulk_delete(&server, 200);
    mount_bulk_delete(&server, 200);
    let deleted = common::client(&server)
        .movie_files()
        .bulk_delete(vec![common::id(999), common::id(205), common::id(101)])
        .await
        .unwrap();
    assert_eq!(raw(&deleted), [999, 205, 101]);
    common::assert_query(
        &server,
        "GET",
        "/api/v3/moviefile",
        &[
            ("movieFileIds", "999"),
            ("movieFileIds", "205"),
            ("movieFileIds", "101"),
        ],
    );
    common::assert_query(&server, "DELETE", "/api/v3/moviefile/bulk", &[]);
    assert_lookups(&server, &[&[999, 205, 101]]);
    assert_deletes(&server, &[&[999, 205], &[101]]);
}

#[tokio::test]
async fn bulk_delete_with_no_id_found_sends_every_id_in_one_delete() {
    let server = InMemory::new();
    mount_lookup(&server, &serde_json::json!([]));
    mount_bulk_delete(&server, 200);
    let deleted = common::client(&server)
        .movie_files()
        .bulk_delete(vec![common::id(998), common::id(999), common::id(998)])
        .await
        .unwrap();

    assert_eq!(raw(&deleted), [998, 999]);
    common::assert_query(
        &server,
        "GET",
        "/api/v3/moviefile",
        &[("movieFileIds", "998"), ("movieFileIds", "999")],
    );
    common::assert_query(&server, "DELETE", "/api/v3/moviefile/bulk", &[]);
    assert_lookups(&server, &[&[998, 999]]);
    assert_deletes(&server, &[&[998, 999]]);
}

#[tokio::test]
async fn bulk_delete_removes_duplicate_ids_and_returns_the_ids_in_send_order() {
    let server = InMemory::new();
    mount_lookup(
        &server,
        &serde_json::json!([
            movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv"),
            movie_file(205, 2, "Other (2023) WEBDL-1080p.mkv")
        ]),
    );
    mount_bulk_delete(&server, 200);
    mount_bulk_delete(&server, 200);
    let deleted = common::client(&server)
        .movie_files()
        .bulk_delete(vec![common::id(101), common::id(205), common::id(101)])
        .await
        .unwrap();

    assert_eq!(raw(&deleted), [101, 205]);
    common::assert_query(
        &server,
        "GET",
        "/api/v3/moviefile",
        &[("movieFileIds", "101"), ("movieFileIds", "205")],
    );
    common::assert_query(&server, "DELETE", "/api/v3/moviefile/bulk", &[]);
    assert_lookups(&server, &[&[101, 205]]);
    assert_deletes(&server, &[&[101], &[205]]);
}

#[tokio::test]
async fn bulk_delete_looks_up_250_ids_in_chunks_of_100_before_any_delete() {
    let server = InMemory::new();
    let ids: Vec<i32> = (1..=250).collect();
    // Odd ids belong to movie 2 and even ids to movie 1, so the groups cut
    // across every lookup chunk.
    let movie_of = |id: i32| id % 2 + 1;
    for chunk in ids.chunks(100) {
        let files: Vec<_> = chunk
            .iter()
            .map(|&id| movie_file(id, movie_of(id), &format!("File {id}.mkv")))
            .collect();
        mount_lookup(&server, &serde_json::Value::Array(files));
    }
    let (odd, even): (Vec<i32>, Vec<i32>) = ids.iter().partition(|&&id| id % 2 == 1);
    mount_bulk_delete(&server, 200);

    let deleted = common::client(&server)
        .movie_files()
        .bulk_delete(ids.iter().map(|&id| common::id(id)).collect())
        .await
        .unwrap();

    assert_eq!(raw(&deleted), [odd.clone(), even.clone()].concat());
    let requests = server.requests();
    let sent: Vec<(&str, usize)> = requests
        .iter()
        .map(|request| {
            let id_count = request
                .query()
                .iter()
                .filter(|(key, _)| key == "movieFileIds")
                .count();
            (request.method().as_str(), id_count)
        })
        .collect();
    assert_eq!(
        sent,
        [
            ("GET", 100),
            ("GET", 100),
            ("GET", 50),
            ("DELETE", 0),
            ("DELETE", 0)
        ],
        "every lookup chunk precedes the deletes"
    );
    for (request, chunk) in requests.iter().take(3).zip(ids.chunks(100)) {
        let expected: Vec<_> = chunk
            .iter()
            .map(|id| ("movieFileIds".to_owned(), id.to_string()))
            .collect();
        assert_eq!(request.query(), expected.as_slice());
    }
    common::assert_query(&server, "DELETE", "/api/v3/moviefile/bulk", &[]);
    assert_deletes(&server, &[&odd, &even]);
}

#[tokio::test]
async fn bulk_delete_failing_second_lookup_chunk_is_returned_unchanged_without_deleting() {
    let server = InMemory::new();
    let ids: Vec<i32> = (1..=150).collect();
    let files: Vec<_> = ids[..100]
        .iter()
        .map(|&id| movie_file(id, 1, &format!("File {id}.mkv")))
        .collect();
    mount_lookup(&server, &serde_json::Value::Array(files));
    server.respond(
        Method::GET,
        "/api/v3/moviefile",
        Canned::status(500).text("lookup failed"),
    );
    server.respond(Method::DELETE, "/api/v3/moviefile/bulk", Canned::ok());

    let error = common::client(&server)
        .movie_files()
        .bulk_delete(ids.iter().map(|&id| common::id(id)).collect())
        .await
        .unwrap_err();

    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 500);
    assert_eq!(message, "lookup failed");
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    let expected_ids: Vec<i32> = (1..=150).collect();
    for (request, chunk) in requests.iter().zip(expected_ids.chunks(100)) {
        assert_eq!(request.method(), Method::GET);
        assert_eq!(request.path(), "/api/v3/moviefile");
        let expected: Vec<_> = chunk
            .iter()
            .map(|id| ("movieFileIds".to_owned(), id.to_string()))
            .collect();
        assert_eq!(request.query(), expected.as_slice());
    }
    common::assert_count(&server, &Method::DELETE, "/api/v3/moviefile/bulk", 0);
}

#[tokio::test]
async fn bulk_delete_with_no_ids_fails_before_any_request() {
    let server = InMemory::new();
    mount_unreachable(&server);

    let error = common::client(&server)
        .movie_files()
        .bulk_delete(Vec::new())
        .await
        .unwrap_err();

    assert_bad_request(
        &error,
        "ids",
        "movie file bulk delete needs at least one id",
    );
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn bulk_delete_lookup_failure_is_returned_unchanged_without_deleting() {
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/moviefile",
        Canned::status(500).text("lookup failed"),
    );

    let error = common::client(&server)
        .movie_files()
        .bulk_delete(vec![common::id(101)])
        .await
        .unwrap_err();

    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 500);
    assert_eq!(message, "lookup failed");
    common::assert_query(
        &server,
        "GET",
        "/api/v3/moviefile",
        &[("movieFileIds", "101")],
    );
    common::assert_count(&server, &Method::GET, "/api/v3/moviefile", 1);
    assert_deletes(&server, &[]);
}

#[tokio::test]
async fn bulk_delete_first_group_failure_is_returned_unchanged() {
    let server = InMemory::new();
    mount_lookup(
        &server,
        &serde_json::json!([
            movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv"),
            movie_file(205, 2, "Other (2023) WEBDL-1080p.mkv")
        ]),
    );
    mount_bulk_delete(&server, 500);
    let error = common::client(&server)
        .movie_files()
        .bulk_delete(vec![common::id(101), common::id(205)])
        .await
        .unwrap_err();

    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    let status = api.status();
    assert_eq!(status, 500);
    common::assert_query(
        &server,
        "GET",
        "/api/v3/moviefile",
        &[("movieFileIds", "101"), ("movieFileIds", "205")],
    );
    common::assert_query(&server, "DELETE", "/api/v3/moviefile/bulk", &[]);
    assert_lookups(&server, &[&[101, 205]]);
    assert_deletes(&server, &[&[101]]);
}

#[tokio::test]
async fn bulk_delete_later_group_failure_names_the_ids_already_deleted() {
    let server = InMemory::new();
    mount_lookup(
        &server,
        &serde_json::json!([
            movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv"),
            movie_file(102, 1, "Movie (2024) Bluray-2160p.mkv"),
            movie_file(205, 2, "Other (2023) WEBDL-1080p.mkv")
        ]),
    );
    mount_bulk_delete(&server, 200);
    mount_bulk_delete(&server, 500);
    let error = common::client(&server)
        .movie_files()
        .bulk_delete(vec![common::id(101), common::id(102), common::id(205)])
        .await
        .unwrap_err();

    let Error::PartialBulkDelete {
        deleted_ids,
        source,
    } = error
    else {
        panic!("expected Error::PartialBulkDelete, got {error:?}");
    };
    assert_eq!(deleted_ids, [common::id(101), common::id(102)]);
    assert!(
        matches!(*source, Error::Api(ref api) if api.status() == 500),
        "{source:?}"
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/moviefile",
        &[
            ("movieFileIds", "101"),
            ("movieFileIds", "102"),
            ("movieFileIds", "205"),
        ],
    );
    common::assert_query(&server, "DELETE", "/api/v3/moviefile/bulk", &[]);
    assert_lookups(&server, &[&[101, 102, 205]]);
    assert_deletes(&server, &[&[101, 102], &[205]]);
}

#[tokio::test]
async fn bulk_delete_failure_after_two_groups_accumulates_both_and_sends_no_later_group() {
    let server = InMemory::new();
    mount_lookup(
        &server,
        &serde_json::json!([
            movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv"),
            movie_file(102, 1, "Movie (2024) Bluray-2160p.mkv"),
            movie_file(205, 2, "Other (2023) WEBDL-1080p.mkv"),
            movie_file(307, 3, "Third (2022) WEBDL-1080p.mkv"),
            movie_file(401, 4, "Fourth (2021) WEBDL-1080p.mkv")
        ]),
    );
    mount_bulk_delete(&server, 200);
    mount_bulk_delete(&server, 200);
    mount_bulk_delete(&server, 500);
    let error = common::client(&server)
        .movie_files()
        .bulk_delete(vec![
            common::id(101),
            common::id(205),
            common::id(102),
            common::id(307),
            common::id(401),
        ])
        .await
        .unwrap_err();

    let Error::PartialBulkDelete {
        deleted_ids,
        source,
    } = error
    else {
        panic!("expected Error::PartialBulkDelete, got {error:?}");
    };
    assert_eq!(
        deleted_ids,
        [common::id(101), common::id(102), common::id(205)],
        "every succeeded group, in send order"
    );
    assert!(
        matches!(*source, Error::Api(ref api) if api.status() == 500),
        "{source:?}"
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/moviefile",
        &[
            ("movieFileIds", "101"),
            ("movieFileIds", "205"),
            ("movieFileIds", "102"),
            ("movieFileIds", "307"),
            ("movieFileIds", "401"),
        ],
    );
    common::assert_query(&server, "DELETE", "/api/v3/moviefile/bulk", &[]);
    assert_lookups(&server, &[&[101, 205, 102, 307, 401]]);
    assert_deletes(&server, &[&[101, 102], &[205], &[307]]);
}

fn raw(ids: &[models::MovieFileId]) -> Vec<i32> {
    ids.iter().map(|id| id.get()).collect()
}
