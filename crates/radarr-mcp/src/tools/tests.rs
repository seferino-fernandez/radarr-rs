//! Tool calls end to end against an in-memory Radarr: admitted, run and
//! finished as the server runs them.

use radarr_core::testing::Canned;
use radarr_core::{CancellationToken, Method};
use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult};
use serde_json::{Value, json};

use super::confirm::ConfirmationChannel;
use super::handler::AppTools;
use super::pipeline::Admission;
use super::test_support::{Radarr, SETTINGS, fixture};

/// A handler talking to `server`.
fn tools_for(server: &Radarr) -> AppTools {
    server.tools_with(SETTINGS)
}

/// Calls tool `name` with `arguments` from a client that cannot confirm.
async fn call(tools: &AppTools, name: &'static str, arguments: Value) -> CallToolResult {
    let request =
        CallToolRequestParams::new(name).with_arguments(serde_json::from_value(arguments).unwrap());
    let entry = &tools.catalog.entries[name];
    let admitted = tools.admit(
        entry,
        &request,
        ConfirmationChannel::None,
        CancellationToken::new(),
    );
    if let Admission::Run(run) = admitted {
        return tools.finish(entry, run.await);
    }
    let Admission::Respond(CallToolResponse::Complete(result)) = admitted else {
        panic!("{name} asked for a confirmation");
    };
    result
}

fn text(result: &CallToolResult) -> &str {
    &result.content[0].as_text().unwrap().text
}

/// The `(method, path, query)` of every request `server` received, the
/// query as `key=value` pairs joined by `&`.
fn received(server: &Radarr) -> Vec<(String, String, String)> {
    server
        .requests()
        .into_iter()
        .map(|request| {
            let query = request
                .query()
                .iter()
                .map(|(key, value)| format!("{key}={value}"))
                .collect::<Vec<_>>()
                .join("&");
            (request.method().to_string(), request.path(), query)
        })
        .collect()
}

#[tokio::test]
async fn add_movie_refuses_a_search_term_as_an_unknown_field() {
    let server = Radarr::new();
    let tools = tools_for(&server);

    let result = call(&tools, "radarr_add_movie", json!({"term": "x"})).await;

    assert_eq!(result.is_error, Some(true));
    assert!(
        text(&result).starts_with("invalid_arguments: unknown field `term`"),
        "{}",
        text(&result)
    );
    assert_eq!(received(&server), []);
}

#[tokio::test]
async fn commit_manual_import_refuses_an_unknown_import_mode() {
    let server = Radarr::new();
    let tools = tools_for(&server);

    let arguments = json!({
        "files": [{"path": "/downloads/heat.mkv", "movieId": 5}],
        "import_mode": "mvoe",
    });
    let result = call(&tools, "radarr_commit_manual_import", arguments).await;

    assert_eq!(result.is_error, Some(true));
    assert_eq!(
        text(&result),
        "invalid_arguments: import_mode: unknown variant; expected one of `auto`, `move`, `copy`"
    );
    assert_eq!(received(&server), []);
}

#[tokio::test]
async fn add_movie_looks_up_the_tmdb_id_then_posts_the_movie() {
    let server = Radarr::new();
    let movie = fixture("movie/the_matrix_lookup");
    server
        .expect(Method::GET, "/api/v3/movie/lookup/tmdb")
        .query("tmdbId", "603")
        .times(1)
        .reply(Canned::json(&movie));
    server
        .expect(Method::POST, "/api/v3/movie")
        .times(1)
        .reply(Canned::status(201).with_json(&fixture("movie/the_matrix_added")));
    let tools = tools_for(&server);

    let result = call(
        &tools,
        "radarr_add_movie",
        json!({
            "tmdb_id": 603,
            "quality_profile_id": 1,
            "root_folder_path": "/movies",
            "monitored": true,
        }),
    )
    .await;

    assert_eq!(result.is_error, Some(false), "{}", text(&result));
    let sent = received(&server);
    assert_eq!(
        sent.iter()
            .map(|(verb, route, query)| (verb.as_str(), route.as_str(), query.as_str()))
            .collect::<Vec<_>>(),
        [
            ("GET", "/api/v3/movie/lookup/tmdb", "tmdbId=603"),
            ("POST", "/api/v3/movie", ""),
        ]
    );
    let requests = server.requests();
    let body: Value = requests[1].body().cloned().unwrap();
    assert_eq!(body["tmdbId"], 603);
    assert_eq!(body["qualityProfileId"], 1);
    assert_eq!(body["rootFolderPath"], "/movies");
    assert_eq!(body["minimumAvailability"], "released");
    assert_eq!(result.structured_content.unwrap()["id"], 9);
}

#[tokio::test]
async fn out_of_range_paging_is_a_decode_error_and_sends_nothing() {
    let server = Radarr::new();
    let tools = tools_for(&server);

    for (arguments, expected) in [
        (
            json!({"page_size": 101}),
            "invalid_arguments: page_size: page_size must be between 1 and 100",
        ),
        (
            json!({"page": 0}),
            "invalid_arguments: page: page starts at 1",
        ),
    ] {
        let result = call(&tools, "radarr_list_history", arguments).await;
        assert_eq!(result.is_error, Some(true));
        assert_eq!(text(&result), expected);
    }
    assert_eq!(received(&server), []);
}

#[tokio::test]
async fn an_omitted_page_size_sends_twenty_five() {
    let server = Radarr::new();
    server
        .expect(Method::GET, "/api/v3/history")
        .times(1)
        .reply(Canned::json(&fixture("history_page/empty_first_page")));
    let tools = tools_for(&server);

    let result = call(&tools, "radarr_list_history", json!({})).await;

    assert_eq!(result.is_error, Some(false), "{}", text(&result));
    let sent = received(&server);
    let query = &sent[0].2;
    assert!(query.contains("page=1"), "{query}");
    assert!(query.contains("pageSize=25"), "{query}");
    assert_eq!(
        result.structured_content.unwrap(),
        json!({"items": [], "count": 0, "page": 1, "page_size": 25, "total_records": 0})
    );
}

#[tokio::test]
async fn a_queued_command_points_at_the_command_tool() {
    let server = Radarr::new();
    server
        .expect(Method::POST, "/api/v3/command")
        .times(1)
        .reply(Canned::status(201).with_json(&fixture("command/queued")));
    let tools = tools_for(&server);

    let result = call(&tools, "radarr_sync_rss", json!({})).await;

    assert_eq!(result.is_error, Some(false), "{}", text(&result));
    assert_eq!(result.structured_content.as_ref().unwrap()["queued"], true);
    assert_eq!(result.content.len(), 2);
    assert!(
        result.content[1]
            .as_text()
            .unwrap()
            .text
            .contains("radarr_get_command")
    );
}

#[tokio::test]
async fn a_provider_list_returns_what_radarr_sent() {
    let server = Radarr::new();
    let indexers = fixture("indexer_list/secret_api_key");
    server
        .expect(Method::GET, "/api/v3/indexer")
        .reply(Canned::json(&indexers));
    let tools = tools_for(&server);

    let result = call(
        &tools,
        "radarr_list_providers",
        json!({"kind": "indexer", "verbose": true}),
    )
    .await;

    assert_eq!(result.is_error, Some(false), "{}", text(&result));
    assert_eq!(result.structured_content.unwrap()["items"], indexers);
}

#[tokio::test]
async fn a_missing_resource_names_its_list_tool() {
    let server = Radarr::new();
    server.fallback(Canned::status(404));
    let tools = tools_for(&server);

    let result = call(&tools, "radarr_get_tag", json!({"id": 5})).await;

    assert_eq!(result.is_error, Some(true));
    assert!(
        text(&result).ends_with("; find valid ids with radarr_list_tags"),
        "{}",
        text(&result)
    );
}

#[tokio::test]
async fn a_refused_write_names_the_field_radarr_refused() {
    let server = Radarr::new();
    let problem = json!({
        "title": "One or more validation errors occurred.",
        "errors": {"label": ["The label field is required."]}
    });
    server
        .expect(Method::POST, "/api/v3/tag")
        .reply(Canned::status(400).text(problem.to_string()));
    let tools = tools_for(&server);

    let result = call(&tools, "radarr_create_tag", json!({"label": "x"})).await;

    assert_eq!(result.is_error, Some(true));
    assert_eq!(
        text(&result),
        "API error (400): label: The label field is required."
    );
}

#[tokio::test]
async fn an_unlistable_event_type_is_refused_without_echoing_it() {
    let server = Radarr::expecting_no_requests();
    let tools = tools_for(&server);

    let result = call(
        &tools,
        "radarr_list_history",
        json!({"event_type": "SENTINEL"}),
    )
    .await;

    assert_eq!(result.is_error, Some(true));
    assert_eq!(
        text(&result),
        "invalid_arguments: event_type: not an event type Radarr can filter by"
    );
}

#[tokio::test]
async fn reading_the_newest_log_file_without_any_says_there_is_none() {
    let server = Radarr::new();
    server.respond(
        Method::GET,
        "/api/v3/log/file/update",
        Canned::json(&json!([])),
    );
    let tools = tools_for(&server);

    let result = call(&tools, "radarr_get_log_file", json!({"source": "update"})).await;

    assert_eq!(result.is_error, Some(true));
    assert_eq!(text(&result), "Radarr has no update log files to read");
}

#[tokio::test]
async fn an_unknown_implementation_names_the_ones_radarr_has() {
    let server = Radarr::new();
    server.respond(
        Method::GET,
        "/api/v3/indexer/schema",
        Canned::json(&json!([{"implementation": "Newznab"}, {"implementation": "Torznab"}])),
    );
    let tools = tools_for(&server);

    let arguments = json!({"kind": "indexer", "implementation": "nope"});
    let result = call(&tools, "radarr_get_provider_schema", arguments).await;

    assert_eq!(result.is_error, Some(true));
    assert_eq!(
        text(&result),
        "no indexer implementation is named \"nope\"; the known ones are Newznab, Torznab"
    );
}

#[tokio::test]
async fn an_implementation_with_several_templates_is_an_error_naming_them() {
    let server = Radarr::new();
    server.respond(
        Method::GET,
        "/api/v3/indexer/schema",
        Canned::json(&json!([{"implementation": "Newznab"}, {"implementation": "newznab"}])),
    );
    let tools = tools_for(&server);

    let arguments = json!({"kind": "indexer", "implementation": "Newznab"});
    let result = call(&tools, "radarr_get_provider_schema", arguments).await;

    assert_eq!(result.is_error, Some(true));
    assert_eq!(
        text(&result),
        "2 indexer templates match \"Newznab\": Newznab, newznab"
    );
}

#[tokio::test]
async fn a_ping_answered_with_an_error_is_a_result() {
    let server = Radarr::new();
    server.respond(Method::GET, "/ping", Canned::status(503));
    let tools = tools_for(&server);

    let result = call(&tools, "radarr_ping_server", json!({})).await;

    assert_eq!(result.is_error, Some(false), "{}", text(&result));
    assert_eq!(
        result.structured_content.unwrap(),
        json!({"status": "error", "httpStatus": 503})
    );
}
