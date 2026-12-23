use radarr_catalog::Operation;
use radarr_catalog::ops::movies::{self, DeleteMovies, ListMovies};
use radarr_core::client::{AddImportExclusion, DeleteFiles, MovieListQuery};
use serde_json::json;

use crate::common::{self, id, page, sent};
use crate::fixtures::fixture;

#[tokio::test]
async fn movies_without_paging_returns_every_record() {
    let (server, client) = common::start();
    let records = fixture("movie_list/three_minimal");
    common::ok(&server, "GET", "/api/v3/movie", &records);
    let params = ListMovies {
        paging: radarr_core::client::Paging::default(),
        ..ListMovies::default()
    };

    let output = movies::List::handle(&client, params).await.unwrap();

    assert_eq!(output.as_value(), &json!({"items": records, "count": 3}));
}

#[tokio::test]
async fn list_movies_reads_the_library_and_cuts_the_page() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/movie",
        &json!([{ "id": 1 }, { "id": 2 }, { "id": 3 }]),
    );
    let params = ListMovies {
        query: MovieListQuery {
            tmdb_id: Some(id(949)),
            ..MovieListQuery::default()
        },
        paging: page(2, 2),
    };

    let output = movies::List::handle(&client, params).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/movie", &[("tmdbId", "949")])]
    );
    assert_eq!(
        output.as_value(),
        &json!({ "items": [{ "id": 3 }], "count": 1, "page": 2, "page_size": 2, "total_records": 3 })
    );
}

#[tokio::test]
async fn delete_movie_sends_both_flags() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/movie/7");
    let delete = DeleteMovies {
        ids: id(7),
        delete_files: DeleteFiles::Delete,
        add_import_exclusion: AddImportExclusion::No,
    };

    let output = movies::Delete::handle(&client, delete).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent(
            "DELETE",
            "/api/v3/movie/7",
            &[("deleteFiles", "true"), ("addImportExclusion", "false")]
        )]
    );
    assert_eq!(output.as_value()["movieIds"], json!([7]));
}

#[tokio::test]
async fn bulk_delete_movies_deletes_through_the_editor() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/movie/editor");
    let delete = DeleteMovies {
        ids: vec![id(1), id(2)],
        delete_files: DeleteFiles::Keep,
        add_import_exclusion: AddImportExclusion::Yes,
    };

    let output = movies::BulkDelete::handle(&client, delete).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/movie/editor", &[])]
    );
    assert_eq!(
        common::body(&server, 0),
        json!({ "movieIds": [1, 2], "deleteFiles": false, "addImportExclusion": true })
    );
    assert_eq!(output.as_value()["count"], 2);
}
