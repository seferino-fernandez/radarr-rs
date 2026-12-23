//! `radarr commands run`: queues any Radarr command by name with an optional
//! inline JSON body, and prints the queued command like `commands get`.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use crate::common::Radarr;

/// A Radarr answering `POST /api/v3/command` with the queued `name` command.
fn queuing(id: i32, name: &str) -> Radarr {
    let radarr = Radarr::new();
    radarr.respond(
        Method::POST,
        "/api/v3/command",
        Canned::status(201).with_json(&queued_command(id, name)),
    );
    radarr
}

/// The bodies of the `POST /api/v3/command` requests `radarr` received.
fn posted(radarr: &Radarr) -> Vec<Option<Value>> {
    radarr
        .requests()
        .iter()
        .filter(|request| request.method() == Method::POST && request.path() == "/api/v3/command")
        .map(|request| request.body().cloned())
        .collect()
}

/// A queued `CommandResource` as Radarr returns it with its 201.
fn queued_command(id: i32, name: &str) -> Value {
    json!({
        "id": id,
        "name": name,
        "commandName": name,
        "priority": "normal",
        "status": "queued",
        "result": "unknown",
        "queued": "2026-10-24T10:00:00Z",
        "trigger": "manual"
    })
}

#[test]
fn commands_run_sends_body_fields_next_to_the_name_and_prints_a_queued_receipt() {
    let server = queuing(61, "Backup");

    let run = server.run([
        "--output",
        "json",
        "-y",
        "commands",
        "run",
        "Backup",
        "--body",
        r#"{"x":1}"#,
    ]);
    assert_eq!(
        run.failure(4),
        "radarr: run queued as command 61; follow it with `radarr commands get 61`\n"
    );
    let printed: Value = serde_json::from_str(&run.out).expect("json stdout");
    assert_eq!(posted(&server), [Some(json!({"name": "Backup", "x": 1}))]);
    assert_eq!(
        printed,
        json!({"operation": "run", "commandIds": [61], "count": 1, "queued": true})
    );
}

#[test]
fn commands_run_rejects_a_non_object_body_without_a_request() {
    let server = queuing(1, "Backup");

    for body in ["[1,2]", r#""/downloads""#, "3", "null"] {
        let run = server.run(["-y", "commands", "run", "Backup", "--body", body]);
        let err = run.failure(2);
        assert!(err.contains("must be a JSON object"), "{err}");
    }
    assert_eq!(posted(&server), []);
}

#[test]
fn commands_run_table_prints_the_queued_receipt() {
    let server = queuing(61, "Backup");

    let run = server.run(["-y", "commands", "run", "Backup"]);
    run.failure(4);
    let table = &run.out;
    assert_eq!(posted(&server), [Some(json!({"name": "Backup"}))]);
    assert!(
        table.contains("| Operation | Command ID | Count | Queued |"),
        "{table}"
    );
    assert!(
        table.contains("| run       | 61         | 1     | Yes    |"),
        "{table}"
    );
}
