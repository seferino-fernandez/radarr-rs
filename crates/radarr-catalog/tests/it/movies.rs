use radarr_catalog::ops::movies::{self, DeleteMovies, ListMovies};
use radarr_catalog::{Listing, Operation};
use radarr_core::client::{AddImportExclusion, DeleteFiles, MovieListQuery, Paging};
use radarr_core::models::{ApplyTags, MovieEditorResource};
use serde_json::json;

use crate::common::{self, id, page, sent};
use crate::fixtures::fixture;

#[tokio::test]
async fn movies_without_paging_returns_every_record() {
    let (server, client) = common::start();
    let records = fixture("movie_list/three_minimal");
    common::ok(&server, "GET", "/api/v3/movie", &records);
    let params = ListMovies {
        paging: Paging::default(),
        ..ListMovies::default()
    };

    let output = movies::List::handle(&client, params).await.unwrap();

    assert_eq!(output, records);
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
        output,
        json!({ "page": 2, "pageSize": 2, "totalRecords": 3, "records": [{ "id": 3 }] })
    );
}

#[tokio::test]
async fn list_movies_pages_when_only_a_page_or_a_size_is_given() {
    let library = fixture("movie_list/three_minimal");
    for (page, page_size, ids, shown_page) in [
        (Some(1), None, vec![1, 2, 3], 1),
        (Some(2), None, vec![], 2),
        (None, Some(2), vec![1, 2], 1),
    ] {
        let (server, client) = common::start();
        common::ok(&server, "GET", "/api/v3/movie", &library);
        let params = ListMovies {
            paging: Paging {
                page,
                page_size,
                ..Paging::default()
            },
            ..ListMovies::default()
        };

        let listed = movies::List::call(&client, params).await.unwrap();

        let Listing::Cut(listed) = listed else {
            panic!("{page:?} {page_size:?}: {listed:?}");
        };
        let listed_ids: Vec<i32> = listed
            .records
            .iter()
            .map(|movie| movie.id.unwrap().get())
            .collect();
        assert_eq!(listed_ids, ids, "{page:?} {page_size:?}");
        assert_eq!(listed.page, Some(shown_page));
        assert_eq!(listed.page_size, page_size.map(u32::cast_signed));
        assert_eq!(listed.total_records, Some(3));
    }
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
    assert_eq!(output["movieIds"], json!([7]));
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
    assert_eq!(output["count"], 2);
}

#[tokio::test]
async fn bulk_calls_without_movies_or_without_a_change_send_nothing() {
    let (server, client) = common::start();
    let unmonitored = MovieEditorResource {
        monitored: Some(false),
        ..MovieEditorResource::default()
    };
    let tagless = MovieEditorResource {
        movie_ids: Some(vec![id(1)]),
        apply_tags: Some(ApplyTags::Add),
        ..unmonitored.clone()
    };
    let unchanged = MovieEditorResource {
        movie_ids: Some(vec![id(1)]),
        move_files: Some(true),
        ..MovieEditorResource::default()
    };
    for editor in [unmonitored, tagless, unchanged] {
        movies::BulkEdit::handle(&client, editor).await.unwrap_err();
    }
    let delete = DeleteMovies {
        ids: Vec::new(),
        delete_files: DeleteFiles::Delete,
        add_import_exclusion: AddImportExclusion::No,
    };
    movies::BulkDelete::handle(&client, delete)
        .await
        .unwrap_err();
    movies::RenamePreview::handle(&client, Vec::new())
        .await
        .unwrap_err();

    assert_eq!(common::received(&server), []);
}
