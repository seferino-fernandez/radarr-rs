//! Tool calls through the MCP protocol, served in-process over an in-memory
//! pipe: read-only enforcement, confirmations, cancelled calls, and every tool
//! running its body.

use std::time::Duration;

use radarr_core::testing::Canned;
use radarr_core::{Method, RadarrClient, SecretString};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use super::connection::{McpConnection, asks_to_confirm, default_settings};
use super::handler::Settings;
use super::test_support::{KEY, Radarr, fixture, logged};

/// A client of tools served on `server`, read-only when `read_only`, that
/// can answer confirmation forms when `eliciting`.
async fn connect(server: &Radarr, read_only: bool, eliciting: bool) -> McpConnection {
    let settings = Settings {
        read_only,
        ..default_settings()
    };
    McpConnection::start(server, settings, eliciting).await
}

fn assert_refused(response: &Value) {
    assert!(
        response.get("error").is_none(),
        "expected tool error: {response}"
    );
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert!(
        text.starts_with("read_only:"),
        "expected read_only: refusal: {response}"
    );
    assert_eq!(response["result"]["isError"], true, "{response}");
    assert!(text.contains("server runs in read-only mode"), "{text}");
    assert!(text.contains("modifies radarr"), "{text}");
    assert!(
        response["result"].get("inputRequests").is_none(),
        "{response}"
    );
}

#[tokio::test]
async fn list_is_filtered_from_complete_served_annotations() {
    let server = Radarr::expecting_no_requests();
    let all = connect(&server, false, false).await.list().await;
    assert_ne!(all, [] as [Value; 0]);
    assert_eq!(connect(&server, false, false).await.list().await, all);
    let expected: Vec<_> = all
        .iter()
        .filter(|tool| tool["annotations"]["readOnlyHint"] == true)
        .cloned()
        .collect();
    assert_ne!(expected, [] as [Value; 0]);
    assert!(expected.len() < all.len());
    let listed = connect(&server, true, false).await.list().await;
    assert!(
        listed
            .iter()
            .all(|tool| tool["annotations"]["readOnlyHint"] == true)
    );
    assert_eq!(listed.len(), expected.len());
    assert_eq!(listed, expected);
    server.assert_no_requests();
}

#[tokio::test]
async fn write_refusal_precedes_validation_and_sends_zero_requests() {
    let server = Radarr::expecting_no_requests();
    let mut client = connect(&server, true, false).await;
    assert_refused(
        &client
            .call("radarr_create_tag", &json!({"label": "test"}))
            .await,
    );
    assert_refused(
        &client
            .call("radarr_create_tag", &json!({"unknown": true}))
            .await,
    );
    assert_refused(
        &client
            .call("radarr_clear_blocklist", &json!({"unknown": true}))
            .await,
    );
    server.assert_no_requests();
}

#[tokio::test]
async fn destructive_refusal_precedes_confirmation() {
    let server = Radarr::expecting_no_requests();
    let normal = connect(&server, false, true)
        .await
        .call("radarr_delete_tag", &json!({"id": 7}))
        .await;
    assert!(normal["result"].get("inputRequests").is_some(), "{normal}");
    let refused = connect(&server, true, true)
        .await
        .call("radarr_delete_tag", &json!({"id": 7}))
        .await;
    assert_refused(&refused);
    server.assert_no_requests();
}

#[tokio::test]
async fn a_client_without_elicitation_runs_a_destructive_tool_unprompted() {
    let server = Radarr::new();
    server
        .expect(Method::DELETE, "/api/v3/tag/7")
        .times(1)
        .reply(Canned::ok());
    let response = connect(&server, false, false)
        .await
        .call("radarr_delete_tag", &json!({"id": 7}))
        .await;
    assert!(
        response["result"].get("inputRequests").is_none(),
        "{response}"
    );
    assert_ne!(response["result"]["isError"], true, "{response}");
    server.verify();
}

#[tokio::test]
async fn read_only_tool_and_unknown_name_behave_as_before() {
    let server = Radarr::new();
    server
        .expect(Method::GET, "/api/v3/tag")
        .times(2)
        .reply(Canned::json(&fixture("tag_list/one")));
    let mut normal = connect(&server, false, false).await;
    let mut read_only = connect(&server, true, false).await;
    let baseline = normal.call("radarr_list_tags", &json!({})).await;
    let result = read_only.call("radarr_list_tags", &json!({})).await;
    assert_ne!(result["result"]["isError"], true, "{result}");
    let text = result["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert_eq!(
        serde_json::from_str::<Value>(text).expect("JSON text"),
        json!({"count": 1, "items": [{"id": 7, "label": "test"}]})
    );
    assert_eq!(result, baseline);
    let unknown = normal.call("no_such_tool", &json!({})).await;
    assert!(unknown.get("error").is_some(), "{unknown}");
    assert_eq!(read_only.call("no_such_tool", &json!({})).await, unknown);
    assert_eq!(server.requests().len(), 2);
}

/// A JSON value `schema` accepts: the first enum value or alternative, the
/// minimum of a number, one element of an array, and an object's required
/// properties.
fn sample(schema: &Value, defs: &Value) -> Value {
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        let name = reference.rsplit('/').next().unwrap_or_default();
        return sample(defs.get(name).unwrap_or(&Value::Null), defs);
    }
    if let Some(value) = schema.get("const") {
        return value.clone();
    }
    if let Some(first) = schema.get("enum").and_then(|values| values.get(0)) {
        return first.clone();
    }
    for key in ["anyOf", "oneOf", "allOf"] {
        if let Some(option) = schema
            .get(key)
            .and_then(Value::as_array)
            .and_then(|options| {
                options
                    .iter()
                    .find(|option| option.get("type") != Some(&json!("null")))
            })
        {
            return sample(option, defs);
        }
    }
    let kind = match schema.get("type") {
        Some(Value::Array(kinds)) => kinds.iter().find(|kind| *kind != "null").cloned(),
        other => other.cloned(),
    };
    match kind.as_ref().and_then(Value::as_str) {
        Some("integer" | "number") => schema.get("minimum").cloned().unwrap_or(json!(1)),
        Some("string") => json!("x"),
        Some("boolean") => json!(false),
        Some("array") => json!([sample(schema.get("items").unwrap_or(&json!({})), defs)]),
        Some("object") => {
            let mut object = serde_json::Map::new();
            let required = schema.get("required").and_then(Value::as_array);
            for name in required.into_iter().flatten().filter_map(Value::as_str) {
                let property = schema
                    .get("properties")
                    .and_then(|properties| properties.get(name))
                    .unwrap_or(&Value::Null);
                object.insert(name.to_owned(), sample(property, defs));
            }
            Value::Object(object)
        }
        _ => json!({}),
    }
}

/// Arguments tool `name` accepts: a sample of its input `schema`, or, for a
/// tool that needs more than its schema says, the least it accepts.
fn accepted(name: &str, schema: &Value) -> Value {
    match name {
        "radarr_bulk_create_exclusions"
        | "radarr_bulk_edit_movie_files"
        | "radarr_bulk_update_quality_definitions" => json!({"resource": [{"id": 1}]}),
        "radarr_bulk_edit_collections" | "radarr_bulk_edit_movies" => {
            json!({"ids": [1], "monitored": true})
        }
        "radarr_bulk_edit_providers" => json!({"kind": "indexer", "ids": [1], "priority": 1}),
        "radarr_commit_manual_import" => json!({
            "files": [{"path": "/downloads/x.mkv", "movie": {"id": 1}}],
            "import_mode": "auto",
        }),
        "radarr_create_import_list_movies" | "radarr_import_movies" => json!({"movies": [{}]}),
        "radarr_get_log_file" => json!({"filename": "radarr.txt"}),
        "radarr_list_movie_files" => json!({"movie_ids": [1]}),
        "radarr_reprocess_manual_import" => json!({"files": [{}]}),
        "radarr_set_config" => json!({"section": "naming", "config": {"id": 1}}),
        "radarr_set_host_config" => json!({"config": {"id": 1}}),
        _ => sample(schema, &schema["$defs"]),
    }
}

/// Every tool runs its own body: called with arguments it accepts against a
/// Radarr that answers every request, it returns content and never an
/// argument error.
#[tokio::test]
async fn every_tool_runs_its_body_with_accepted_arguments() {
    let server = Radarr::new();
    server.fallback(Canned::json(&json!([])));
    let mut client = connect(&server, false, false).await;
    let mut failures = Vec::new();
    for tool in client.list().await {
        let name = tool["name"].as_str().expect("a tool name");
        let arguments = accepted(name, &tool["inputSchema"]);
        let response = client.call(name, &arguments).await;
        let result = &response["result"];
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        if response.get("error").is_some()
            || result["content"].as_array().is_none_or(Vec::is_empty)
            || text.starts_with("invalid_arguments")
        {
            failures.push(format!("{name} {arguments}: {response}"));
        }
    }
    assert_eq!(failures, [] as [String; 0], "{failures:#?}");
}

#[tokio::test]
async fn exactly_the_destructive_tools_ask_first() {
    let server = Radarr::new();
    server.fallback(Canned::json(&json!([])));
    let mut client = connect(&server, false, true).await;
    let mut wrong = Vec::new();
    for tool in client.list().await {
        let name = tool["name"].as_str().expect("a tool name");
        let arguments = accepted(name, &tool["inputSchema"]);
        let response = client.call(name, &arguments).await;
        if asks_to_confirm(&response) != (tool["annotations"]["destructiveHint"] == true) {
            wrong.push(format!("{name} {arguments}: {response}"));
        }
    }
    assert_eq!(wrong, [] as [String; 0], "{wrong:#?}");
}

/// Destructive calls and the message that confirms each.
fn confirmations() -> [(&'static str, Value, &'static str); 3] {
    [
        (
            "radarr_delete_movie",
            json!({"id": 7, "delete_files": true}),
            "Delete movie 7 and its files?\n\n\
             radarr_delete_movie {\"delete_files\":true,\"id\":7}",
        ),
        (
            "radarr_remove_queue_items",
            json!({"ids": [5]}),
            "Remove queue item 5 and delete its download from the download client?\n\n\
             radarr_remove_queue_items {\"ids\":[5]}",
        ),
        (
            "radarr_restart_server",
            json!({}),
            "Restart server?\n\nradarr_restart_server {}",
        ),
    ]
}

#[tokio::test]
async fn a_confirmation_shows_the_question_and_the_arguments_as_sent() {
    let server = Radarr::expecting_no_requests();
    let mut modern = connect(&server, false, true).await;
    let mut legacy =
        McpConnection::start_with_protocol(&server, default_settings(), "2025-06-18", true).await;
    for (name, arguments, expected) in confirmations() {
        let asked = modern.call(name, &arguments).await;
        assert_eq!(
            asked["result"]["inputRequests"]["confirm"]["params"]["message"], expected,
            "{asked}"
        );
        let (_declined, forms) = legacy
            .call_handling_elicitations(
                name,
                &arguments,
                |_| json!({"result": {"action": "decline"}}),
            )
            .await;
        assert_eq!(forms[0]["params"]["message"], expected, "{forms:?}");
    }
    server.assert_no_requests();
}

#[tokio::test]
async fn a_confirmation_is_never_logged() {
    let server = Radarr::expecting_no_requests();
    let arguments = json!({"config": {"id": 1, "apiKey": "SENTINEL"}});
    let (forms, log) = logged(async {
        let asked = connect(&server, false, true)
            .await
            .call("radarr_set_host_config", &arguments)
            .await;
        let mut legacy =
            McpConnection::start_with_protocol(&server, default_settings(), "2025-06-18", true)
                .await;
        let (_declined, forms) = legacy
            .call_handling_elicitations(
                "radarr_set_host_config",
                &arguments,
                |_| json!({"result": {"action": "decline"}}),
            )
            .await;
        [asked.to_string(), forms[0].to_string()]
    })
    .await;
    for form in forms {
        assert!(form.contains("SENTINEL"), "{form}");
    }
    assert!(log.contains("call_tool"), "{log}");
    assert!(!log.contains("SENTINEL"), "{log}");
    server.assert_no_requests();
}

#[tokio::test]
async fn legacy_2025_06_18_elicitation_sends_form_and_handles_declines_and_errors() {
    let server = Radarr::expecting_no_requests();
    let mut client =
        McpConnection::start_with_protocol(&server, default_settings(), "2025-06-18", true).await;

    for (reply, expected_fragment) in [
        (
            json!({"result": {"action": "decline"}}),
            "the client declined",
        ),
        (
            json!({"result": {"action": "cancel"}}),
            "the client cancelled",
        ),
        (
            json!({"result": {"action": "accept", "content": {"confirm": false}}}),
            "did not confirm",
        ),
        (json!({"result": {"action": "accept"}}), "did not confirm"),
        (
            json!({"error": {"code": -32601, "message": "method not found"}}),
            "confirmation elicitation failed",
        ),
    ] {
        let (response, elicitations) = client
            .call_handling_elicitations("radarr_delete_tag", &json!({"id": 7}), |_| reply.clone())
            .await;
        assert_eq!(elicitations.len(), 1, "{reply}");
        let params = &elicitations[0]["params"];
        assert!(
            params["message"]
                .as_str()
                .unwrap_or_default()
                .contains("radarr_delete_tag"),
            "{params}"
        );
        assert_eq!(
            params["requestedSchema"]["required"],
            json!(["confirm"]),
            "{params}"
        );
        assert_eq!(response["result"]["isError"], true, "{response}");
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        assert!(
            text.starts_with("confirmation_declined:") && text.contains(expected_fragment),
            "{text} (expected `{expected_fragment}`)"
        );
    }
    server.assert_no_requests();
}

/// A Radarr that accepts every request.
fn accepting() -> Radarr {
    let server = Radarr::new();
    server.fallback(Canned::ok());
    server
}

#[tokio::test]
async fn a_call_cancelled_before_it_starts_sends_nothing() {
    let server = accepting();
    let mut client = connect(&server, false, false).await;

    client
        .call_and_cancel("radarr_delete_tag", &json!({"id": 7}))
        .await;

    server.assert_no_requests();
}

#[tokio::test]
async fn a_call_cancelled_while_its_form_is_open_sends_nothing_once_accepted() {
    let server = accepting();
    let mut client =
        McpConnection::start_with_protocol(&server, default_settings(), "2025-06-18", true).await;

    client
        .call_and_cancel_the_form("radarr_delete_tag", &json!({"id": 7}))
        .await;

    server.assert_no_requests();
}

/// Accepts the next request on `listener`, returning its connection and its
/// request line without the protocol version.
async fn accept(listener: &TcpListener) -> (TcpStream, String) {
    let (mut socket, _peer) = tokio::time::timeout(Duration::from_secs(15), listener.accept())
        .await
        .expect("a request before the timeout")
        .expect("the listener accepts");
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(socket.read_u8().await.expect("the whole request head"));
    }
    let head = String::from_utf8(head).expect("an ASCII request head");
    let (request, _headers) = head.split_once(" HTTP/1.1\r\n").expect("a request line");
    (socket, request.to_owned())
}

/// Answers the request on `socket` with the JSON `body` and closes it.
async fn answer(mut socket: TcpStream, body: &str) {
    let reply = format!(
        "HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    );
    socket.write_all(reply.as_bytes()).await.unwrap();
}

/// Calls that read from Radarr before they change anything: the tool, its
/// arguments, the read and what Radarr answers.
fn reads_before_writes() -> [(&'static str, Value, &'static str, Value); 5] {
    let movie = json!({"id": 1, "tmdbId": 603, "title": "The Matrix"});
    let provider = json!({"id": 1, "implementation": "Newznab", "fields": []});
    let page = json!({"page": 1, "pageSize": 1000, "totalRecords": 1, "records": [{"id": 1}]});
    [
        (
            "radarr_bulk_delete_movie_files",
            json!({"ids": [7]}),
            "GET /api/v3/moviefile?movieFileIds=7",
            json!([{"id": 7, "movieId": 1}]),
        ),
        (
            "radarr_add_movie",
            json!({"tmdb_id": 603, "quality_profile_id": 1, "root_folder_path": "/movies"}),
            "GET /api/v3/movie/lookup/tmdb?tmdbId=603",
            movie.clone(),
        ),
        (
            "radarr_set_movie_monitored",
            json!({"id": 1, "monitored": false}),
            "GET /api/v3/movie/1",
            movie,
        ),
        (
            "radarr_clear_blocklist",
            json!({}),
            "GET /api/v3/blocklist",
            page,
        ),
        (
            "radarr_test_provider",
            json!({"kind": "indexer", "id": 1}),
            "GET /api/v3/indexer/1",
            provider,
        ),
    ]
}

#[tokio::test]
async fn a_call_cancelled_while_it_reads_never_sends_its_change() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let radarr = RadarrClient::builder()
        .api_key(SecretString::from(KEY))
        .base_url(format!("http://{}", listener.local_addr().unwrap()))
        .build()
        .unwrap();
    let mut client = McpConnection::over(radarr).await;

    for (tool, arguments, read, found) in reads_before_writes() {
        let call = client.begin(tool, &arguments).await;
        let (reading, first) = accept(&listener).await;
        assert!(first.starts_with(read), "{tool}: {first}");
        client.cancel(call).await;
        answer(reading, &found.to_string()).await;

        // The next requests belong to the next calls, not to the cancelled one.
        for _ in 0..2 {
            let list = client.begin("radarr_list_tags", &json!({})).await;
            let (listing, next) = accept(&listener).await;
            assert_eq!(next, "GET /api/v3/tag", "after a cancelled {tool}");
            answer(listing, "[]").await;
            client.response(list).await;
        }
    }
}

#[tokio::test]
async fn legacy_2025_06_18_read_only_and_invalid_args_fail_before_elicitation() {
    let server = Radarr::expecting_no_requests();
    let read_only = Settings {
        read_only: true,
        ..default_settings()
    };
    let mut ro_client =
        McpConnection::start_with_protocol(&server, read_only, "2025-06-18", true).await;
    let (refused, ro_elicitations) = ro_client
        .call_handling_elicitations("radarr_delete_tag", &json!({"id": 7}), |_| {
            panic!("read-only mode must not elicit")
        })
        .await;
    assert_refused(&refused);
    assert_eq!(ro_elicitations, [] as [Value; 0]);

    let mut rw_client =
        McpConnection::start_with_protocol(&server, default_settings(), "2025-06-18", true).await;
    let (invalid, invalid_elicitations) = rw_client
        .call_handling_elicitations("radarr_delete_tag", &json!({"id": "bad"}), |_| {
            panic!("invalid arguments must not elicit")
        })
        .await;
    assert_eq!(invalid["result"]["isError"], true, "{invalid}");
    assert!(
        invalid["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .starts_with("invalid_arguments:"),
        "{invalid}"
    );
    assert_eq!(invalid_elicitations, [] as [Value; 0]);
    server.assert_no_requests();
}
