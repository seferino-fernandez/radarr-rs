//! Tests for `radarr auto-tagging` against an in-memory Radarr.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use crate::common::Radarr;

/// A Radarr serving `body` for `GET endpoint`.
fn serving(endpoint: &str, body: &Value) -> Radarr {
    let radarr = Radarr::new();
    radarr.respond(Method::GET, endpoint, Canned::json(body));
    radarr
}

/// Runs `args` against `radarr` and returns stdout, asserting success.
fn stdout(radarr: &Radarr, args: &[&str]) -> String {
    radarr.run(args).success().to_owned()
}

fn rules() -> Value {
    json!([
        {
            "id": 1,
            "name": "Recent",
            "removeTagsAutomatically": true,
            "tags": [2, 5],
            "specifications": [
                {"name": "Year", "implementation": "YearSpecification", "fields": []},
                {"name": "Genre", "implementation": "GenreSpecification", "fields": []}
            ]
        },
        {
            "id": 2,
            "name": "Kids",
            "removeTagsAutomatically": false,
            "tags": [7],
            "specifications": [
                {"name": "Genre", "implementation": "GenreSpecification", "fields": []}
            ]
        }
    ])
}

/// The trimmed cells of the table row that mentions `needle`.
fn row_cells(table: &str, needle: &str) -> Vec<String> {
    table
        .lines()
        .find(|line| line.contains(needle))
        .unwrap_or_default()
        .split('|')
        .map(str::trim)
        .filter(|cell| !cell.is_empty())
        .map(str::to_string)
        .collect()
}

#[test]
fn list_table_shows_yes_no_and_the_tags() {
    let server = serving("/api/v3/autotagging", &rules());

    let table = stdout(&server, &["auto-tagging", "list"]);
    assert_eq!(
        row_cells(&table, "Remove Tags Automatically"),
        ["ID", "Name", "Remove Tags Automatically", "Tags"],
        "{table}"
    );
    assert_eq!(
        row_cells(&table, "Recent"),
        ["1", "Recent", "Yes", "2, 5"],
        "{table}"
    );
    assert_eq!(
        row_cells(&table, "Kids"),
        ["2", "Kids", "No", "7"],
        "{table}"
    );
}

#[test]
fn list_csv_keeps_true_false() {
    let server = serving("/api/v3/autotagging", &rules());

    assert_eq!(
        stdout(&server, &["--output", "csv", "auto-tagging", "list"]),
        "id,name,removeTagsAutomatically,tags\n\
         1,Recent,true,\"2, 5\"\n\
         2,Kids,false,7\n"
    );
}

#[test]
fn empty_list_prints_the_table_empty_state() {
    let server = serving("/api/v3/autotagging", &json!([]));

    assert_eq!(stdout(&server, &["auto-tagging", "list"]), "No results.\n");
}

#[test]
fn schema_prints_json_by_default() {
    // A template field Radarr adds later must survive the JSON output.
    let templates = json!([{
        "implementation": "YearSpecification",
        "implementationName": "Year",
        "fields": [{"name": "min", "value": 0, "futureFieldKey": "kept"}],
        "infoLink": "https://wiki"
    }]);
    let server = serving("/api/v3/autotagging/schema", &templates);

    let printed = stdout(&server, &["auto-tagging", "schema"]);
    let parsed: Value = serde_json::from_str(&printed).unwrap_or_default();
    assert_eq!(parsed, templates);
}

#[test]
fn schema_rejects_a_tabular_output_before_any_request() {
    let server = serving("/api/v3/autotagging/schema", &json!([]));

    for format in ["csv", "table"] {
        let run = server.run(["-o", format, "auto-tagging", "schema"]);
        assert_eq!(
            run.failure(2),
            format!(
                "radarr: `auto-tagging schema` cannot write --output {format}; it supports json\n"
            )
        );
        assert_eq!(run.out, "");
    }
    assert_eq!(server.requests(), [], "no request for a rejected format");
}

#[test]
fn update_puts_the_body_to_its_id() {
    let server = Radarr::new();
    let rule = json!({
        "id": 3,
        "name": "Renamed",
        "removeTagsAutomatically": false,
        "tags": [1],
        "specifications": []
    });
    server.respond(
        Method::PUT,
        "/api/v3/autotagging/{id}",
        Canned::status(202).with_json(&rule),
    );

    let run = server.run_with_stdin(
        [
            "--output",
            "csv",
            "auto-tagging",
            "update",
            "3",
            "--file",
            "-",
        ],
        &rule.to_string(),
    );
    assert_eq!(
        run.success(),
        "id,name,removeTagsAutomatically,tags\n3,Renamed,false,1\n"
    );
    let requests = server.requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert_eq!(requests[0].method(), &Method::PUT);
    assert_eq!(requests[0].path(), "/api/v3/autotagging/3");
    assert_eq!(requests[0].body(), Some(&rule));
}

#[test]
fn delete_prints_the_receipt_with_auto_tagging_ids() {
    let server = Radarr::new();
    server.respond(Method::DELETE, "/api/v3/autotagging/{id}", Canned::ok());

    let printed = stdout(
        &server,
        &["-y", "--output", "json", "auto-tagging", "delete", "4"],
    );
    let parsed: Value = serde_json::from_str(&printed).unwrap_or_default();
    assert_eq!(
        parsed,
        json!({"operation": "delete", "autoTaggingIds": [4], "count": 1, "queued": false})
    );
    let requests = server.requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert_eq!(requests[0].method(), &Method::DELETE);
    assert_eq!(requests[0].path(), "/api/v3/autotagging/4");
}
