//! Every tool that takes `verbose`, against records holding what a typed model
//! drops or writes another way: nulls, an id of 0, a time with an offset, a
//! whole number in a decimal field and a field this client does not know.

use std::collections::BTreeSet;

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Map, Value, json};

use Answer::{Array, Page};

use super::catalog::Catalog;
use super::connection::{McpConnection, text};
use super::test_support::{Radarr, fixture};

/// How Radarr answers a tool.
#[derive(Clone, Copy, PartialEq)]
enum Answer {
    /// With an array.
    Array,
    /// With a page object.
    Page,
}

/// The fields a compact view computes instead of copying.
const COMPUTED: [&str; 2] = ["qualityName", "movieCount"];

/// Arguments of a bulk edit.
const EDIT: &str = r#"{"ids": [1], "monitored": true}"#;
/// Arguments of a tool that adds movies.
const MOVIES: &str = r#"{"movies": [{"tmdbId": 603}]}"#;
/// Arguments of a provider tool.
const INDEXERS: &str = r#"{"kind": "indexer"}"#;

/// Each tool that takes `verbose`: its other arguments, the request it sends,
/// how Radarr answers and the fixture of one record.
const ROWS: &[(&str, &str, &str, Answer, &str)] = &[
    (
        "radarr_bulk_edit_collections",
        EDIT,
        "PUT /api/v3/collection",
        Array,
        "collection/all_fields",
    ),
    (
        "radarr_bulk_edit_movie_files",
        r#"{"resource": [{"id": 1}]}"#,
        "PUT /api/v3/moviefile/bulk",
        Array,
        "movie_file/dune_part_two",
    ),
    (
        "radarr_bulk_edit_movies",
        EDIT,
        "PUT /api/v3/movie/editor",
        Array,
        "movie/all_fields",
    ),
    (
        "radarr_create_import_list_movies",
        MOVIES,
        "POST /api/v3/importlist/movie",
        Array,
        "movie/all_fields",
    ),
    (
        "radarr_get_provider_schema",
        INDEXERS,
        "GET /api/v3/indexer/schema",
        Array,
        "indexer/all_fields",
    ),
    (
        "radarr_import_movies",
        MOVIES,
        "POST /api/v3/movie/import",
        Array,
        "movie/all_fields",
    ),
    (
        "radarr_list_blocklist",
        "{}",
        "GET /api/v3/blocklist",
        Page,
        "blocklist/all_fields",
    ),
    (
        "radarr_list_calendar",
        "{}",
        "GET /api/v3/calendar",
        Array,
        "movie/all_fields",
    ),
    (
        "radarr_list_collections",
        "{}",
        "GET /api/v3/collection",
        Array,
        "collection/all_fields",
    ),
    (
        "radarr_list_exclusions",
        "{}",
        "GET /api/v3/exclusions/paged",
        Page,
        "exclusion/all_fields",
    ),
    (
        "radarr_list_history",
        "{}",
        "GET /api/v3/history",
        Page,
        "history/all_fields",
    ),
    (
        "radarr_list_import_list_movies",
        "{}",
        "GET /api/v3/importlist/movie",
        Array,
        "import_list_movie/all_fields",
    ),
    (
        "radarr_list_movie_files",
        r#"{"movie_ids": [1]}"#,
        "GET /api/v3/moviefile",
        Array,
        "movie_file/dune_part_two",
    ),
    (
        "radarr_list_movies",
        "{}",
        "GET /api/v3/movie",
        Array,
        "movie/all_fields",
    ),
    (
        "radarr_list_providers",
        INDEXERS,
        "GET /api/v3/indexer",
        Array,
        "indexer/all_fields",
    ),
    (
        "radarr_list_queue",
        "{}",
        "GET /api/v3/queue",
        Page,
        "queue/all_fields",
    ),
    (
        "radarr_list_wanted_cutoff",
        "{}",
        "GET /api/v3/wanted/cutoff",
        Page,
        "movie/all_fields",
    ),
    (
        "radarr_list_wanted_missing",
        "{}",
        "GET /api/v3/wanted/missing",
        Page,
        "movie/all_fields",
    ),
    (
        "radarr_lookup_movie",
        r#"{"term": "x"}"#,
        "GET /api/v3/movie/lookup",
        Array,
        "movie/all_fields",
    ),
    (
        "radarr_search_releases",
        r#"{"movie_id": 1}"#,
        "GET /api/v3/release",
        Array,
        "release/all_fields",
    ),
];

/// `record` with an id of 0, a field this client does not know, and every time
/// written with an offset.
fn unusual(record: &Map<String, Value>) -> Value {
    let mut unusual = record.clone();
    for value in unusual.values_mut() {
        if let Some(time) = value.as_str().and_then(|text| text.strip_suffix('Z')) {
            *value = format!("{time}+00:00").into();
        }
    }
    unusual.insert("id".to_owned(), json!(0));
    unusual.insert("futureField".to_owned(), json!({"z": null, "a": 0}));
    unusual.into()
}

/// Calls `tool` against a Radarr that answers `request` with `sent`, and
/// returns the structured result.
async fn result(tool: &str, arguments: &Value, request: &str, sent: &Value) -> Value {
    let server = Radarr::new();
    let (method, route) = request.split_once(' ').unwrap();
    let method: Method = method.parse().unwrap();
    server.respond(method, route, Canned::json(sent));
    let mut connection = McpConnection::open(&server).await;
    let mut response = connection.call(tool, arguments).await;
    assert_ne!(
        response["result"]["isError"],
        true,
        "{tool}: {}",
        text(&response)
    );
    response["result"]["structuredContent"].take()
}

/// The records of a list result.
fn records(result: &Value) -> &Value {
    result.get("items").unwrap_or(&result["records"])
}

/// Asserts that each of the `shown` items of `tool` holds some of the fields
/// of the item in `sent`, each as sent.
fn assert_compact(tool: &str, shown: &Value, sent: &Value) {
    let (shown, sent) = (shown.as_array().unwrap(), sent.as_array().unwrap());
    assert_eq!(shown.len(), sent.len(), "{tool}");
    for (item, whole) in shown.iter().zip(sent) {
        let (item, whole) = (item.as_object().unwrap(), whole.as_object().unwrap());
        assert!(
            item.len() > 1 && item.len() < whole.len(),
            "{tool}: {item:?}"
        );
        let copied = item
            .iter()
            .filter(|(key, _)| !COMPUTED.contains(&key.as_str()));
        for (key, value) in copied {
            assert_eq!(Some(value), whole.get(key), "{tool}: {key}");
        }
    }
}

#[tokio::test]
async fn a_result_holds_what_radarr_sent_verbose_or_not() {
    for &(tool, arguments, request, answer, record) in ROWS {
        let record = fixture(record);
        let record = record.as_object().unwrap();
        let nulls: Value = record
            .keys()
            .map(|key| (key.clone(), Value::Null))
            .collect();
        let list = json!([unusual(record), nulls]);
        let page = json!({
            "page": 1, "futureField": 0, "sortKey": null, "totalRecords": 2, "records": list
        });
        let sent = if answer == Page { &page } else { &list };
        let mut arguments: Value = serde_json::from_str(arguments).unwrap();

        arguments["verbose"] = json!(true);
        let verbose = result(tool, &arguments, request, sent).await;
        assert_eq!(records(&verbose), &list, "{tool}");

        arguments["verbose"] = json!(false);
        let mut compact = result(tool, &arguments, request, sent).await;
        assert_compact(tool, records(&compact), &list);

        if answer == Page {
            assert_eq!(verbose, page, "{tool}");
            compact["records"] = list;
            assert_eq!(compact, page, "{tool}");
        }
    }
}

#[test]
fn every_tool_that_takes_verbose_has_a_row() {
    let catalog = Catalog::new();
    let takes_verbose: BTreeSet<&str> = catalog
        .entries
        .iter()
        .filter(|(_, entry)| entry.declared_keys.iter().any(|key| **key == *"verbose"))
        .map(|(tool, _)| *tool)
        .collect();
    let rows: BTreeSet<&str> = ROWS.iter().map(|(tool, ..)| *tool).collect();
    assert_eq!(rows, takes_verbose);
}
