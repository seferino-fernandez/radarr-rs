use radarr_catalog::Operation;
use radarr_catalog::ops::movie_files;
use serde_json::json;

use crate::common::{self, id, sent};

#[tokio::test]
async fn delete_movie_file_deletes_it() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/moviefile/5");

    let output = movie_files::Delete::handle(&client, id(5)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/moviefile/5", &[])]
    );
    assert_eq!(output.as_value()["movieFileIds"], json!([5]));
}

#[tokio::test]
async fn bulk_delete_movie_files_reads_their_movies_then_deletes_per_movie() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/moviefile",
        &json!([{ "id": 5, "movieId": 1 }, { "id": 6, "movieId": 1 }]),
    );
    common::empty(&server, "DELETE", "/api/v3/moviefile/bulk");

    let output = movie_files::BulkDelete::handle(&client, vec![id(5), id(6)])
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [
            sent(
                "GET",
                "/api/v3/moviefile",
                &[("movieFileIds", "5"), ("movieFileIds", "6")]
            ),
            sent("DELETE", "/api/v3/moviefile/bulk", &[]),
        ]
    );
    assert_eq!(output.as_value()["movieFileIds"], json!([5, 6]));
}
