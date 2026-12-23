//! Goldens of the `tools/call` result envelope a client receives: a list, a
//! tool error and a result over the response budget.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use super::connection::{McpConnection, default_settings};
use super::handler::Settings;
use super::test_support::{Radarr, fixture};

/// The `result` of calling tool `name` with `arguments` and `settings` on
/// a Radarr that lists one tag and two movies and finds no tag by id.
async fn call(settings: Settings, name: &str, arguments: Value) -> Value {
    let server = Radarr::new();
    server.respond(
        Method::GET,
        "/api/v3/tag",
        Canned::json(&fixture("tag_list/one")),
    );
    server.respond(Method::GET, "/api/v3/tag/{id}", Canned::status(404));
    server.respond(
        Method::GET,
        "/api/v3/movie",
        Canned::json(&fixture("movie_list/dune_and_heat")),
    );
    let response = McpConnection::start(&server, settings, false)
        .await
        .call(name, &arguments)
        .await;
    response["result"].clone()
}

#[tokio::test]
async fn a_list_result() {
    let result = call(default_settings(), "radarr_list_tags", json!({})).await;
    insta::assert_json_snapshot!(result);
}

#[tokio::test]
async fn an_error_result() {
    let result = call(default_settings(), "radarr_get_tag", json!({"id": 5})).await;
    insta::assert_json_snapshot!(result);
}

#[tokio::test]
async fn an_oversized_result() {
    let settings = Settings {
        max_response_bytes: 256,
        ..default_settings()
    };
    let result = call(settings, "radarr_list_movies", json!({"verbose": true})).await;
    insta::assert_json_snapshot!(result);
}
