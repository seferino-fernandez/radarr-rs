use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

#[tokio::test]
async fn movie_file_get_decodes_response() {
    let (server, client) = common::server();
    let response =
        serde_json::json!({"id": 10, "movieId": 5, "relativePath": "Heat.mkv", "size": 1_048_576});
    server.respond(Method::GET, "/api/v3/moviefile/10", Canned::json(&response));

    let result = client.movie_files().get(common::id(10)).await.unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<models::MovieFileResource>(response).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/moviefile/10", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/moviefile/10").len(),
        1,
        "GET /api/v3/moviefile/10"
    );
}

#[tokio::test]
async fn movie_file_delete_sends_delete() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/moviefile/10", Canned::status(204));

    client.movie_files().delete(common::id(10)).await.unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/moviefile/10", &[]);
    assert_eq!(
        common::sent_to(&server, &Method::DELETE, "/api/v3/moviefile/10").len(),
        1,
        "DELETE /api/v3/moviefile/10"
    );
}

#[tokio::test]
async fn movie_file_list_queries_movie_id() {
    let (server, client) = common::server();
    let fixture = serde_json::json!([
        {"id": 10, "movieId": 5, "relativePath": "Heat.mkv", "size": 1_048_576}
    ]);
    server.respond(Method::GET, "/api/v3/moviefile", Canned::json(&fixture));

    let files = client
        .movie_files()
        .list(radarr_core::client::MovieFileQuery {
            movie_ids: vec![common::id(5)],
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].movie_id, Some(common::id(5)));
    assert_eq!(files[0].size, Some(1_048_576));
    assert_eq!(
        files,
        serde_json::from_value::<Vec<models::MovieFileResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/moviefile", &[("movieId", "5")]);
    assert_ne!(
        common::sent_to(&server, &Method::GET, "/api/v3/moviefile")
            .into_iter()
            .filter(|request| request
                .query()
                .iter()
                .any(|(key, value)| key == "movieId" && value == "5"))
            .count(),
        0,
        "GET /api/v3/moviefile"
    );
}
