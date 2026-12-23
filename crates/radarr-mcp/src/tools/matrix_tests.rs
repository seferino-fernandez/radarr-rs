//! Checks run against every tool or every combination: an unknown argument
//! for each tool, read-only mode for each tool, and the confirmation of
//! destructive and other tools in each mode for each kind of client.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use super::connection::{McpConnection, asks_to_confirm, default_settings, is_error, text};
use super::handler::Settings;
use super::test_support::Radarr;
use crate::config::ConfirmDestructive;

/// The names of `tools` whose `readOnlyHint` is `read_only`.
fn names_where_read_only(tools: &[Value], read_only: bool) -> Vec<String> {
    tools
        .iter()
        .filter(|tool| (tool["annotations"]["readOnlyHint"] == true) == read_only)
        .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
        .collect()
}

#[tokio::test]
async fn every_tool_refuses_an_unknown_argument_before_any_request() {
    let server = Radarr::expecting_no_requests();
    let mut client = McpConnection::open(&server).await;
    let mut failures = Vec::new();
    for tool in client.list().await {
        let name = tool["name"].as_str().expect("a tool name");
        let response = client.call(name, &json!({"no_such_argument": 1})).await;
        let refused = is_error(&response)
            && text(&response).starts_with("invalid_arguments: unknown field `no_such_argument`");
        if !refused {
            failures.push(format!("{name}: {response}"));
        }
    }
    assert_eq!(failures, [] as [String; 0]);
}

#[tokio::test]
async fn read_only_mode_hides_and_refuses_every_write_tool() {
    let server = Radarr::expecting_no_requests();
    let all = McpConnection::open(&server).await.list().await;
    let writes = names_where_read_only(&all, false);
    let reads = names_where_read_only(&all, true);
    assert!(!writes.is_empty() && !reads.is_empty());

    let settings = Settings {
        read_only: true,
        ..default_settings()
    };
    let mut client = McpConnection::start(&server, settings, false).await;
    let listed: Vec<String> = client
        .list()
        .await
        .iter()
        .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(listed, reads, "read-only mode lists exactly the read tools");

    let mut failures = Vec::new();
    for name in &writes {
        let response = client.call(name, &json!({})).await;
        let refused = is_error(&response)
            && text(&response).starts_with("read_only:")
            && !asks_to_confirm(&response);
        if !refused {
            failures.push(format!("{name}: {response}"));
        }
    }
    assert_eq!(failures, [] as [String; 0]);
}

/// What a call does in one cell of the confirmation matrix.
#[derive(Debug, PartialEq)]
enum Outcome {
    /// Runs without asking.
    Runs,
    /// Asks the client, then runs once the client accepts.
    AsksThenRuns,
    /// Is refused because the client cannot confirm.
    Refused,
}

/// Calls `tool` with `arguments` in `mode` from a client that can answer
/// confirmation forms when `eliciting`, accepting any it is asked, and
/// reports what happened.
async fn outcome(
    mode: ConfirmDestructive,
    eliciting: bool,
    tool: &str,
    arguments: &Value,
) -> Outcome {
    let server = Radarr::new();
    server.respond(Method::DELETE, "/api/v3/tag/{id}", Canned::ok());
    server.respond(
        Method::POST,
        "/api/v3/tag",
        Canned::json(&json!({"id": 1, "label": "x"})),
    );
    let settings = Settings {
        confirm_destructive: mode,
        ..default_settings()
    };
    let mut client = McpConnection::start(&server, settings, eliciting).await;
    let first = client.call(tool, arguments).await;
    if is_error(&first) {
        assert!(
            text(&first).starts_with("confirmation_required:"),
            "{first}"
        );
        assert_eq!(server.requests().len(), 0, "a refused call sent requests");
        return Outcome::Refused;
    }
    if !asks_to_confirm(&first) {
        assert_eq!(server.requests().len(), 1, "{first}");
        return Outcome::Runs;
    }
    assert_eq!(
        server.requests().len(),
        0,
        "a call sent before confirmation"
    );
    let accepted = client
        .call_answering(
            tool,
            arguments,
            &json!({"action": "accept", "content": {"confirm": true}}),
        )
        .await;
    assert!(!is_error(&accepted), "{accepted}");
    assert_eq!(server.requests().len(), 1, "{accepted}");
    Outcome::AsksThenRuns
}

#[tokio::test]
async fn each_mode_client_and_tool_kind_confirms_as_configured() {
    use ConfirmDestructive::{Auto, Off, Require};
    use Outcome::{AsksThenRuns, Refused, Runs};

    let destructive = ("radarr_delete_tag", json!({"id": 7}));
    let plain = ("radarr_create_tag", json!({"label": "x"}));
    let cells = [
        (Auto, true, &destructive, AsksThenRuns),
        (Auto, false, &destructive, Runs),
        (Auto, true, &plain, Runs),
        (Auto, false, &plain, Runs),
        (Require, true, &destructive, AsksThenRuns),
        (Require, false, &destructive, Refused),
        (Require, true, &plain, Runs),
        (Require, false, &plain, Runs),
        (Off, true, &destructive, Runs),
        (Off, false, &destructive, Runs),
        (Off, true, &plain, Runs),
        (Off, false, &plain, Runs),
    ];
    let mut wrong = Vec::new();
    for (mode, eliciting, (tool, arguments), expected) in cells {
        let actual = outcome(mode, eliciting, tool, arguments).await;
        if actual != expected {
            wrong.push(format!(
                "{mode:?} eliciting={eliciting} {tool}: {actual:?}, expected {expected:?}"
            ));
        }
    }
    assert_eq!(wrong, [] as [String; 0]);
}

/// Calls `tool` with `arguments` in `mode` from a legacy client speaking
/// `protocol` that answers any `elicitation/create` request with accept, and
/// reports what happened.
async fn legacy_outcome(
    protocol: &'static str,
    mode: ConfirmDestructive,
    eliciting: bool,
    tool: &str,
    arguments: &Value,
) -> Outcome {
    let server = Radarr::new();
    server.respond(Method::DELETE, "/api/v3/tag/{id}", Canned::ok());
    server.respond(
        Method::POST,
        "/api/v3/tag",
        Canned::json(&json!({"id": 1, "label": "x"})),
    );
    let settings = Settings {
        confirm_destructive: mode,
        ..default_settings()
    };
    let mut client =
        McpConnection::start_with_protocol(&server, settings, protocol, eliciting).await;
    let (response, elicitations) = client
        .call_handling_elicitations(
            tool,
            arguments,
            |_req| json!({"result": {"action": "accept", "content": {"confirm": true}}}),
        )
        .await;
    assert!(
        !asks_to_confirm(&response),
        "legacy must not use MRTR: {response}"
    );
    if is_error(&response) {
        assert!(
            text(&response).starts_with("confirmation_required:"),
            "{response}"
        );
        assert_eq!(elicitations, [] as [Value; 0]);
        assert_eq!(server.requests().len(), 0, "a refused call sent requests");
        return Outcome::Refused;
    }
    assert_eq!(server.requests().len(), 1, "{response}");
    if elicitations.is_empty() {
        Outcome::Runs
    } else {
        assert_eq!(elicitations.len(), 1, "{elicitations:?}");
        Outcome::AsksThenRuns
    }
}

#[tokio::test]
async fn legacy_2025_06_18_and_2025_11_25_clients_confirm_via_peer_elicitation() {
    use ConfirmDestructive::{Auto, Off, Require};
    use Outcome::{AsksThenRuns, Refused, Runs};

    let destructive = ("radarr_delete_tag", json!({"id": 7}));
    let plain = ("radarr_create_tag", json!({"label": "x"}));
    let mut wrong = Vec::new();
    for protocol in ["2025-06-18", "2025-11-25"] {
        let cells = [
            (Auto, true, &destructive, AsksThenRuns),
            (Auto, false, &destructive, Runs),
            (Auto, true, &plain, Runs),
            (Auto, false, &plain, Runs),
            (Require, true, &destructive, AsksThenRuns),
            (Require, false, &destructive, Refused),
            (Require, true, &plain, Runs),
            (Require, false, &plain, Runs),
            (Off, true, &destructive, Runs),
            (Off, false, &destructive, Runs),
            (Off, true, &plain, Runs),
            (Off, false, &plain, Runs),
        ];
        for (mode, eliciting, (tool, arguments), expected) in cells {
            let actual = legacy_outcome(protocol, mode, eliciting, tool, arguments).await;
            if actual != expected {
                wrong.push(format!(
                    "{protocol} {mode:?} eliciting={eliciting} {tool}: {actual:?}, expected {expected:?}"
                ));
            }
        }
    }
    assert_eq!(wrong, [] as [String; 0]);
}

#[tokio::test]
async fn pre_2025_06_18_client_cannot_elicit_even_when_advertising_capability() {
    let destructive = ("radarr_delete_tag", json!({"id": 7}));
    assert_eq!(
        legacy_outcome(
            "2025-03-26",
            ConfirmDestructive::Auto,
            true,
            destructive.0,
            &destructive.1
        )
        .await,
        Outcome::Runs
    );
    assert_eq!(
        legacy_outcome(
            "2025-03-26",
            ConfirmDestructive::Require,
            true,
            destructive.0,
            &destructive.1,
        )
        .await,
        Outcome::Refused
    );
}
