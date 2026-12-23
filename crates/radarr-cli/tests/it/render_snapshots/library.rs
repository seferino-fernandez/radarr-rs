//! Movies, their files and collections.

use radarr_core::Method;
use serde_json::{Value, json};

use super::harness::{Case, get, list, render};
use crate::fixtures::fixture;

fn movie() -> Value {
    fixture("movie/dune_part_two")
}

fn movie_file() -> Value {
    fixture("movie_file/dune_part_two")
}

fn movie_reads() -> Vec<Case> {
    let mut cases = list(
        "movies list",
        &[],
        "/api/v3/movie",
        &json!([movie()]),
        false,
    );
    cases.push(get("movies get", &["7"], "/api/v3/movie/{id}", &movie()));
    cases.extend(list(
        "movies lookup",
        &["Dune"],
        "/api/v3/movie/lookup",
        &json!([movie()]),
        false,
    ));
    cases.extend(list(
        "movies rename-preview",
        &["--movie-ids", "7"],
        "/api/v3/rename",
        &json!([{"movieId": 7, "movieFileId": 11, "existingPath": "/movies/Dune.mkv", "newPath": "/movies/Dune (2024).mkv"}]),
        false,
    ));
    cases.extend(list(
        "movies alternative-titles",
        &["--movie-id", "7"],
        "/api/v3/alttitle",
        &json!([{"id": 1, "movieMetadataId": 7, "title": "Duna: Parte Dos", "sourceType": "tmdb"}]),
        false,
    ));
    cases.extend(list(
        "movies extra-files",
        &["7"],
        "/api/v3/extrafile",
        &json!([{"id": 1, "movieId": 7, "movieFileId": 11, "relativePath": "Dune.en.srt", "extension": ".srt", "type": "subtitle"}]),
        false,
    ));
    cases.extend(list(
        "movies credits",
        &["--movie-id", "7"],
        "/api/v3/credit",
        &json!([{"id": 1, "movieMetadataId": 7, "personName": "Denis Villeneuve", "type": "crew", "department": "Directing", "job": "Director", "character": null, "order": 0}]),
        false,
    ));
    cases
}

fn movie_writes() -> Vec<Case> {
    vec![
        Case::new("movies create", "ok")
            .args(&[
                "--tmdb-id",
                "603",
                "--quality-profile-id",
                "4",
                "--root-folder-path",
                "/movies",
            ])
            .json(
                Method::GET,
                "/api/v3/movie/lookup/tmdb",
                &fixture("movie/the_matrix_lookup"),
            )
            .json(
                Method::POST,
                "/api/v3/movie",
                &fixture("movie/the_matrix_added"),
            ),
        Case::new("movies update", "ok")
            .args(&["7", "--file", "-"])
            .stdin(&movie())
            .json(Method::PUT, "/api/v3/movie/{id}", &movie()),
        Case::new("movies set-monitored", "ok")
            .args(&["7", "--monitored", "true"])
            .json(Method::GET, "/api/v3/movie/{id}", &movie())
            .json(Method::PUT, "/api/v3/movie/{id}", &movie()),
        Case::new("movies delete", "ok")
            .args(&["7"])
            .ok(Method::DELETE, "/api/v3/movie/{id}"),
        Case::new("movies bulk-edit", "ok")
            .args(&["--ids", "7", "--monitored", "true"])
            .json(Method::PUT, "/api/v3/movie/editor", &json!([movie()])),
        Case::new("movies bulk-delete", "ok")
            .args(&["--ids", "7,3"])
            .ok(Method::DELETE, "/api/v3/movie/editor"),
        Case::new("movies import", "ok")
            .args(&["--file", "-"])
            .stdin(&json!([movie()]))
            .json(Method::POST, "/api/v3/movie/import", &json!([movie()])),
    ]
}

fn movie_files() -> Vec<Case> {
    let mut cases = list(
        "movie-files list",
        &["--movie-ids", "7"],
        "/api/v3/moviefile",
        &json!([movie_file()]),
        false,
    );
    cases.extend([
        get(
            "movie-files get",
            &["11"],
            "/api/v3/moviefile/{id}",
            &movie_file(),
        ),
        Case::new("movie-files update", "ok")
            .args(&["11", "--file", "-"])
            .stdin(&movie_file())
            .json(Method::PUT, "/api/v3/moviefile/{id}", &movie_file()),
        Case::new("movie-files bulk-edit", "ok")
            .args(&["--file", "-"])
            .stdin(&json!([movie_file()]))
            .json(
                Method::PUT,
                "/api/v3/moviefile/bulk",
                &json!([movie_file()]),
            ),
        Case::new("movie-files delete", "ok")
            .args(&["11"])
            .ok(Method::DELETE, "/api/v3/moviefile/{id}"),
        Case::new("movie-files bulk-delete", "ok")
            .args(&["--ids", "11"])
            .json(Method::GET, "/api/v3/moviefile", &json!([movie_file()]))
            .ok(Method::DELETE, "/api/v3/moviefile/bulk"),
    ]);
    cases
}

fn collections() -> Vec<Case> {
    let collection = fixture("collection/dune");
    let mut cases = list(
        "collections list",
        &[],
        "/api/v3/collection",
        &json!([collection]),
        false,
    );
    cases.extend([
        get(
            "collections get",
            &["6"],
            "/api/v3/collection/{id}",
            &collection,
        ),
        Case::new("collections update", "ok")
            .args(&["6", "--file", "-"])
            .stdin(&collection)
            .json(Method::PUT, "/api/v3/collection/{id}", &collection),
        Case::new("collections bulk-edit", "ok")
            .args(&["--ids", "6", "--monitored", "true"])
            .json(Method::PUT, "/api/v3/collection", &json!([collection])),
    ]);
    cases
}

/// Every case of this area.
pub(super) fn cases() -> Vec<Case> {
    [movie_reads(), movie_writes(), movie_files(), collections()]
        .into_iter()
        .flatten()
        .collect()
}

#[test]
fn movies_render() {
    render(
        [movie_reads(), movie_writes()]
            .into_iter()
            .flatten()
            .collect(),
    );
}

#[test]
fn movie_files_render() {
    render(movie_files());
}

#[test]
fn collections_render() {
    render(collections());
}
