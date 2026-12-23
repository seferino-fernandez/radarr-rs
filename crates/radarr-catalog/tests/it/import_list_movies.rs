use radarr_catalog::Operation;
use radarr_catalog::ops::import_list_movies;
use radarr_core::client::ImportListMoviesQuery;
use serde_json::json;

use crate::common::{self, sent};

#[tokio::test]
async fn list_import_list_movies_sends_every_category_flag() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/importlist/movie",
        &json!([{ "title": "Heat", "tmdbId": 949 }]),
    );
    let query = ImportListMoviesQuery {
        trending: true,
        ..ImportListMoviesQuery::default()
    };

    let output = import_list_movies::List::handle(&client, query)
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent(
            "GET",
            "/api/v3/importlist/movie",
            &[
                ("includeRecommendations", "false"),
                ("includeTrending", "true"),
                ("includePopular", "false")
            ]
        )]
    );
    assert_eq!(output.as_value()[0]["tmdbId"], 949);
}
