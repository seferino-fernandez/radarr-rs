//! The checks every tool call passes before it runs, in order: the
//! read-only gate, undeclared argument keys, decoding, the operation's own
//! checks, then confirmation. Each check runs before anything with an effect, so a malformed call never
//! prompts the user and a refused call never reaches Radarr. After the call
//! runs, [`AppTools::finish`] adds next-step hints and applies the budget.

use radarr_core::CancellationToken;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, JsonObject,
};

use super::arguments::undeclared_keys;
use super::budget::enforce_response_budget;
use super::catalog::{Entry, Prepared, ToolFuture};
use super::confirm::{ConfirmationChannel, confirmation_message};
use super::error::{NOT_FOUND, tool_error};
use super::handler::AppTools;
use crate::config::ConfirmDestructive;

/// The hint a successful command-queuing call adds to its result.
const QUEUED_HINT: &str = "The command is queued; read its progress with radarr_get_command.";

impl AppTools {
    /// Checks `request` for the tool `entry` up to and including
    /// confirmation, decoding its arguments once.
    ///
    /// `channel` describes how the client can answer a confirmation form. The
    /// call sends no further request once `cancel` is cancelled.
    pub(super) fn admit(
        &self,
        entry: &Entry,
        request: &CallToolRequestParams,
        channel: ConfirmationChannel,
        cancel: CancellationToken,
    ) -> Admission {
        if self.settings.read_only && !entry.read_only {
            return refused(format!(
                "read_only: the server runs in read-only mode and tool '{}' modifies radarr",
                request.name
            ));
        }
        let empty = JsonObject::new();
        let arguments = request.arguments.as_ref().unwrap_or(&empty);
        if let Some(refusal) = undeclared_keys(arguments, &entry.declared_keys) {
            return refused(refusal);
        }
        let client = self.client.clone().with_cancellation(cancel);
        let Prepared { call, question } = match (entry.prepare)(client, arguments) {
            Ok(prepared) => prepared,
            Err(refusal) => return refused(refusal),
        };
        let Some(question) = question else {
            return Admission::Run(call);
        };
        match self.gate(channel) {
            Gate::Run => return Admission::Run(call),
            Gate::LegacyElicit => {
                let message = confirmation_message(&question, &request.name, arguments);
                return Admission::ElicitThenRun(call, message);
            }
            Gate::Refuse => {
                return refused(format!(
                    "confirmation_required: tool '{}' is destructive and this client cannot \
                     confirm it; use a client that supports form elicitation, or set \
                     confirm_destructive = \"auto\"",
                    request.name
                ));
            }
            Gate::Mrtr => {}
        }
        let Some(sealed) = request.request_state.as_deref() else {
            let message = confirmation_message(&question, &request.name, arguments);
            return Admission::Respond(
                match self.confirmations.request(request, arguments, message) {
                    Ok(input_required) => input_required.into(),
                    Err(refusal) => tool_error(refusal).into(),
                },
            );
        };
        match self.confirmations.verify(sealed, request, arguments) {
            Ok(()) => Admission::Run(call),
            Err(message) => refused(message),
        }
    }

    /// Whether a destructive call runs, asks for a confirmation first, or is
    /// refused.
    fn gate(&self, channel: ConfirmationChannel) -> Gate {
        match (self.settings.confirm_destructive, channel) {
            (ConfirmDestructive::Off, _)
            | (ConfirmDestructive::Auto, ConfirmationChannel::None) => Gate::Run,
            (ConfirmDestructive::Auto | ConfirmDestructive::Require, ConfirmationChannel::Mrtr) => {
                Gate::Mrtr
            }
            (
                ConfirmDestructive::Auto | ConfirmDestructive::Require,
                ConfirmationChannel::LegacyElicitation,
            ) => Gate::LegacyElicit,
            (ConfirmDestructive::Require, ConfirmationChannel::None) => Gate::Refuse,
        }
    }

    /// Finishes a completed call to the tool `entry`: names the list tool in a
    /// not-found error, points a queued command at its read tool, then
    /// replaces a result over the budget.
    pub(super) fn finish(&self, entry: &Entry, mut result: CallToolResult) -> CallToolResult {
        if result.is_error == Some(true) {
            if let Some(ContentBlock::Text(text)) = result.content.first_mut()
                && text.text.starts_with(NOT_FOUND)
                && let Some(list_tool) = entry.id_source()
            {
                text.text.push_str("; find valid ids with ");
                text.text.push_str(list_tool);
            }
        } else if result
            .structured_content
            .as_ref()
            .and_then(|value| value.get("queued"))
            .and_then(serde_json::Value::as_bool)
            == Some(true)
        {
            result.content.push(ContentBlock::text(QUEUED_HINT));
        }
        enforce_response_budget(entry, result, self.settings.max_response_bytes)
    }
}

/// What an admitted tool call does next.
pub(super) enum Admission {
    /// Runs the decoded call.
    Run(ToolFuture),
    /// Asks a legacy `2025-06-18` client to confirm the message over its peer
    /// connection, then runs the decoded call if accepted. The message holds
    /// the arguments, secrets included, so it goes nowhere but to the client.
    ElicitThenRun(ToolFuture, String),
    /// Ends the call with this response: a tool error, or the request to
    /// confirm it.
    Respond(CallToolResponse),
}

/// Whether a destructive call must be confirmed before it runs.
enum Gate {
    Run,
    Mrtr,
    LegacyElicit,
    Refuse,
}

/// The tool error ending a call with `message`.
fn refused(message: String) -> Admission {
    Admission::Respond(tool_error(message).into())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use radarr_core::CancellationToken;
    use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock};
    use serde_json::{Value, json};

    use crate::config::ConfirmDestructive;
    use crate::tools::confirm::ConfirmationChannel;
    use crate::tools::handler::{AppTools, Settings};
    use crate::tools::pipeline::Admission;
    use crate::tools::test_support::{SETTINGS, tools, tools_with};

    /// Admits `request` for its catalogued tool.
    fn admit(
        tools: &AppTools,
        request: &CallToolRequestParams,
        channel: ConfirmationChannel,
    ) -> Admission {
        let entry = &tools.catalog.entries[request.name.as_ref()];
        tools.admit(entry, request, channel, CancellationToken::new())
    }

    /// Whether `admit` lets the call run.
    fn runs(admitted: &Admission) -> bool {
        matches!(admitted, Admission::Run(_))
    }

    fn call(name: &'static str, arguments: Value) -> CallToolRequestParams {
        CallToolRequestParams::new(name).with_arguments(serde_json::from_value(arguments).unwrap())
    }

    fn answered(
        mut request: CallToolRequestParams,
        sealed: &str,
        answer: Value,
    ) -> CallToolRequestParams {
        request.request_state = Some(sealed.to_owned());
        request.with_input_responses(BTreeMap::from([("confirm".to_owned(), answer)]))
    }

    fn accept() -> Value {
        json!({"action": "accept", "content": {"confirm": true}})
    }

    /// The text of the tool error `admit` ends the call with.
    fn refusal(admitted: Admission) -> String {
        let Admission::Respond(CallToolResponse::Complete(result)) = admitted else {
            panic!("expected a completed tool error");
        };
        assert_eq!(result.is_error, Some(true));
        result.content[0].as_text().unwrap().text.clone()
    }

    /// The sealed state of the confirmation `admit` asks for.
    fn prompt(tools: &AppTools, request: &CallToolRequestParams) -> String {
        let Admission::Respond(CallToolResponse::InputRequired(input)) =
            admit(tools, request, ConfirmationChannel::Mrtr)
        else {
            panic!("expected a confirmation request");
        };
        input.request_state.unwrap()
    }

    fn delete_movie() -> CallToolRequestParams {
        call("radarr_delete_movie", json!({"id": 7}))
    }

    #[test]
    fn a_confirmed_call_runs_once_and_a_replayed_state_is_refused() {
        let tools = tools();
        let shared = tools.clone();
        let sealed = prompt(&tools, &delete_movie());
        let confirmed = answered(delete_movie(), &sealed, accept());

        assert!(
            runs(&admit(&tools, &confirmed, ConfirmationChannel::Mrtr)),
            "the confirmed call runs"
        );
        let replayed = refusal(admit(&shared, &confirmed, ConfirmationChannel::Mrtr));
        assert!(replayed.starts_with("confirmation_replayed:"), "{replayed}");
    }

    #[test]
    fn a_declined_prompt_can_be_confirmed_afterwards() {
        let tools = tools();
        let sealed = prompt(&tools, &delete_movie());
        let declined = answered(delete_movie(), &sealed, json!({"action": "decline"}));
        let message = refusal(admit(&tools, &declined, ConfirmationChannel::Mrtr));
        assert!(message.starts_with("confirmation_declined:"), "{message}");

        let confirmed = answered(delete_movie(), &sealed, accept());
        assert!(runs(&admit(&tools, &confirmed, ConfirmationChannel::Mrtr)));
    }

    #[test]
    fn a_mistyped_argument_on_a_destructive_tool_fails_before_any_prompt() {
        let tools = tools();
        for channel in [
            ConfirmationChannel::Mrtr,
            ConfirmationChannel::LegacyElicitation,
        ] {
            let request = call("radarr_delete_movie", json!({"id": "SENTINEL"}));
            let message = refusal(admit(&tools, &request, channel));
            assert_eq!(message, "invalid_arguments: id: invalid type; expected i32");

            let missing = refusal(admit(
                &tools,
                &call("radarr_delete_movie", json!({})),
                channel,
            ));
            assert_eq!(missing, "invalid_arguments: missing field `id`");
        }
    }

    /// Calls whose arguments have the right types but that the operation
    /// refuses, with the refusal of each.
    fn malformed_calls() -> Vec<(&'static str, Value, &'static str)> {
        vec![
            (
                "radarr_commit_manual_import",
                json!({"import_mode": "move", "files": []}),
                "files: must be a non-empty JSON array of objects",
            ),
            (
                "radarr_commit_manual_import",
                json!({"import_mode": "move", "files": [{"path": 5}]}),
                "files: invalid type; expected a string",
            ),
            (
                "radarr_commit_manual_import",
                json!({"import_mode": "move", "files": [{"path": "/SENTINEL"}]}),
                "files: file 0 has no movie id",
            ),
            (
                "radarr_commit_manual_import",
                json!({"import_mode": "move", "files": [{"path": "/SENTINEL", "movie": {"id": 7}}, {"movie": {"id": 7}}]}),
                "files: file 1 has no path",
            ),
            (
                "radarr_set_host_config",
                json!({"config": "SENTINEL"}),
                "config: must be a JSON object",
            ),
            (
                "radarr_set_host_config",
                json!({"config": {"id": 1, "port": "SENTINEL"}}),
                "config: invalid type; expected i32",
            ),
            (
                "radarr_set_host_config",
                json!({"config": {"apiKey": "SENTINEL"}}),
                "id: the settings have no id; edit the ones Radarr returns",
            ),
            (
                "radarr_run_command",
                json!({"name": " "}),
                "name: the command name must not be blank",
            ),
            (
                "radarr_run_command",
                json!({"name": "Backup", "body": "SENTINEL"}),
                "body: must be a JSON object",
            ),
            (
                "radarr_run_command",
                json!({"name": "Backup", "body": {"name": "SENTINEL"}}),
                "body: its name differs from the command name",
            ),
            (
                "radarr_delete_tag",
                json!({"id": -41_276}),
                "id: not a positive identifier",
            ),
            (
                "radarr_delete_provider",
                json!({"kind": "indexer", "id": -41_276}),
                "id: not a positive identifier",
            ),
            (
                "radarr_bulk_delete_providers",
                json!({"kind": "indexer", "ids": [-41_276]}),
                "ids: not a positive identifier",
            ),
        ]
    }

    /// Edits that change nothing, half of a tag change, and lookups that name
    /// nothing or too much, with the refusal of each.
    fn empty_calls() -> Vec<(&'static str, Value, &'static str)> {
        vec![
            (
                "radarr_bulk_edit_movies",
                json!({"ids": [1], "move_files": true}),
                "settings: name at least one setting to change",
            ),
            (
                "radarr_bulk_edit_movies",
                json!({"ids": [1], "tags": [2]}),
                "tags: give tags and apply_tags together",
            ),
            (
                "radarr_bulk_edit_movies",
                json!({"ids": [1], "monitored": true, "apply_tags": "add"}),
                "tags: give tags and apply_tags together",
            ),
            (
                "radarr_bulk_edit_collections",
                json!({"ids": [1]}),
                "settings: name at least one setting to change",
            ),
            (
                "radarr_bulk_edit_custom_formats",
                json!({"ids": [], "include_custom_format_when_renaming": true}),
                "ids: name at least one custom format to edit",
            ),
            (
                "radarr_bulk_edit_providers",
                json!({"kind": "indexer", "ids": [], "priority": 1}),
                "ids: name at least one indexer to edit",
            ),
            (
                "radarr_bulk_edit_providers",
                json!({"kind": "indexer", "ids": [1]}),
                "settings: name at least one setting to change",
            ),
            (
                "radarr_bulk_edit_providers",
                json!({"kind": "indexer", "ids": [1], "tags": [2]}),
                "tags: give tags and apply_tags together",
            ),
            (
                "radarr_search_movie",
                json!({"movie_ids": []}),
                "movie_ids: name at least one movie to search for",
            ),
            (
                "radarr_preview_movie_rename",
                json!({"movie_ids": []}),
                "movie_ids: name at least one movie to preview",
            ),
            (
                "radarr_list_movie_files",
                json!({}),
                "movie_ids: name at least one movie or movie file",
            ),
            (
                "radarr_list_movie_files",
                json!({"movie_ids": [1], "movie_file_ids": [9]}),
                "movie_file_ids: Radarr ignores them next to movie ids; give one or the other",
            ),
        ]
    }

    /// The tools that refuse an empty `ids` list on its own, and what each says
    /// it needs one of.
    const NEEDS_IDS: [(&str, &str); 9] = [
        ("radarr_bulk_delete_movies", "movie to delete"),
        ("radarr_bulk_edit_movies", "movie to edit"),
        ("radarr_bulk_edit_collections", "collection to edit"),
        ("radarr_grab_queue_items", "queue item to grab"),
        ("radarr_remove_queue_items", "queue item to remove"),
        ("radarr_bulk_delete_exclusions", "exclusion to delete"),
        (
            "radarr_bulk_delete_custom_formats",
            "custom format to delete",
        ),
        ("radarr_bulk_delete_movie_files", "movie file to delete"),
        ("radarr_bulk_delete_providers", "provider to delete"),
    ];

    #[test]
    fn a_call_its_operation_refuses_neither_asks_nor_runs() {
        let tools = tools();
        let without_ids = NEEDS_IDS.map(|(name, target)| {
            let arguments = if name == "radarr_bulk_delete_providers" {
                json!({"kind": "indexer", "ids": []})
            } else {
                json!({"ids": []})
            };
            (name, arguments, format!("ids: name at least one {target}"))
        });
        let calls = malformed_calls()
            .into_iter()
            .chain(empty_calls())
            .map(|(name, arguments, expected)| (name, arguments, expected.to_owned()))
            .chain(without_ids);
        for (name, arguments, expected) in calls {
            for channel in [
                ConfirmationChannel::Mrtr,
                ConfirmationChannel::LegacyElicitation,
            ] {
                let message = refusal(admit(&tools, &call(name, arguments.clone()), channel));
                assert_eq!(message, format!("invalid_arguments: {expected}"), "{name}");
            }
        }
    }

    #[test]
    fn a_malformed_retry_does_not_spend_the_confirmation() {
        let tools = tools();
        let host = |config: Value| call("radarr_set_host_config", json!({"config": config}));
        let sealed = prompt(&tools, &host(json!({"id": 1})));

        let malformed = answered(host(json!("SENTINEL")), &sealed, accept());
        assert_eq!(
            refusal(admit(&tools, &malformed, ConfirmationChannel::Mrtr)),
            "invalid_arguments: config: must be a JSON object"
        );

        let confirmed = answered(host(json!({"id": 1})), &sealed, accept());
        assert!(runs(&admit(&tools, &confirmed, ConfirmationChannel::Mrtr)));
    }

    #[test]
    fn an_undeclared_key_fails_before_decoding_and_any_prompt() {
        let request = call("radarr_delete_movie", json!({"id": "x", "SENTINEL": 1}));
        let message = refusal(admit(&tools(), &request, ConfirmationChannel::Mrtr));
        assert!(
            message.starts_with("invalid_arguments: unknown field `SENTINEL`; accepted: "),
            "{message}"
        );
        let no_arguments = call("radarr_list_tags", json!({"page": 1}));
        assert_eq!(
            refusal(admit(&tools(), &no_arguments, ConfirmationChannel::Mrtr)),
            "invalid_arguments: unknown field `page`; this tool takes no arguments"
        );
    }

    #[test]
    fn the_read_only_gate_precedes_argument_checks() {
        let tools = tools_with(Settings {
            read_only: true,
            ..SETTINGS
        });
        let message = refusal(admit(
            &tools,
            &call("radarr_delete_movie", json!({"x": 1})),
            ConfirmationChannel::Mrtr,
        ));
        assert!(message.starts_with("read_only:"), "{message}");
        assert!(runs(&admit(
            &tools,
            &call("radarr_list_tags", json!({})),
            ConfirmationChannel::Mrtr
        )));
    }

    fn with_confirm(confirm_destructive: ConfirmDestructive) -> AppTools {
        tools_with(Settings {
            confirm_destructive,
            ..SETTINGS
        })
    }

    #[test]
    fn require_refuses_a_destructive_call_from_a_client_that_cannot_elicit() {
        let message = refusal(admit(
            &with_confirm(ConfirmDestructive::Require),
            &delete_movie(),
            ConfirmationChannel::None,
        ));
        assert!(message.starts_with("confirmation_required:"), "{message}");
        assert!(message.contains("radarr_delete_movie"), "{message}");
    }

    #[test]
    fn each_mode_runs_asks_or_refuses_as_documented() {
        for (mode, channel, outcome) in [
            (ConfirmDestructive::Auto, ConfirmationChannel::Mrtr, "mrtr"),
            (
                ConfirmDestructive::Auto,
                ConfirmationChannel::LegacyElicitation,
                "legacy",
            ),
            (ConfirmDestructive::Auto, ConfirmationChannel::None, "run"),
            (
                ConfirmDestructive::Require,
                ConfirmationChannel::Mrtr,
                "mrtr",
            ),
            (
                ConfirmDestructive::Require,
                ConfirmationChannel::LegacyElicitation,
                "legacy",
            ),
            (
                ConfirmDestructive::Require,
                ConfirmationChannel::None,
                "refuse",
            ),
            (ConfirmDestructive::Off, ConfirmationChannel::Mrtr, "run"),
            (
                ConfirmDestructive::Off,
                ConfirmationChannel::LegacyElicitation,
                "run",
            ),
            (ConfirmDestructive::Off, ConfirmationChannel::None, "run"),
        ] {
            let actual = match admit(&with_confirm(mode), &delete_movie(), channel) {
                Admission::Run(_) => "run",
                Admission::ElicitThenRun(..) => "legacy",
                Admission::Respond(CallToolResponse::InputRequired(_)) => "mrtr",
                Admission::Respond(_) => "refuse",
            };
            assert_eq!(actual, outcome, "{mode:?} with channel={channel:?}");
        }
        let read = call("radarr_list_tags", json!({}));
        assert!(runs(&admit(
            &with_confirm(ConfirmDestructive::Require),
            &read,
            ConfirmationChannel::None
        )));
    }

    #[test]
    fn out_of_range_paging_is_refused_before_anything_runs() {
        for (arguments, expected) in [
            (
                json!({"page": 0}),
                "invalid_arguments: page: page starts at 1",
            ),
            (
                json!({"page_size": 101}),
                "invalid_arguments: page_size: page_size must be between 1 and 100",
            ),
        ] {
            let message = refusal(admit(
                &tools(),
                &call("radarr_list_history", arguments),
                ConfirmationChannel::Mrtr,
            ));
            assert_eq!(message, expected);
        }
    }

    fn error(text: &str) -> CallToolResult {
        CallToolResult::error(vec![ContentBlock::text(text)])
    }

    /// Finishes a `result` of tool `name`.
    fn finish(tools: &AppTools, name: &str, result: CallToolResult) -> CallToolResult {
        tools.finish(&tools.catalog.entries[name], result)
    }

    #[test]
    fn a_not_found_error_names_the_tool_that_lists_the_ids_it_takes() {
        let hinted = |name| {
            let finished = finish(&tools(), name, error("not_found: gone"));
            finished.content[0].as_text().unwrap().text.clone()
        };
        for (name, list_tool) in [
            ("radarr_get_movie", "radarr_list_movies"),
            ("radarr_refresh_movie", "radarr_list_movies"),
            ("radarr_search_movie", "radarr_list_movies"),
            ("radarr_set_movie_monitored", "radarr_list_movies"),
            ("radarr_bulk_delete_movie_files", "radarr_list_movie_files"),
            ("radarr_remove_queue_items", "radarr_list_queue"),
            ("radarr_remove_blocklist_item", "radarr_list_blocklist"),
        ] {
            assert_eq!(
                hinted(name),
                format!("not_found: gone; find valid ids with {list_tool}")
            );
        }
        for name in [
            "radarr_list_movies",
            "radarr_list_movie_files",
            "radarr_add_movie",
            "radarr_create_tag",
            "radarr_get_naming_config_examples",
            "radarr_ping_server",
            "radarr_set_config",
        ] {
            assert_eq!(hinted(name), "not_found: gone", "{name}");
        }
    }

    #[test]
    fn another_error_gets_no_hint() {
        let finished = finish(&tools(), "radarr_get_movie", error("API error (500)"));
        assert_eq!(
            finished.content[0].as_text().unwrap().text,
            "API error (500)"
        );
    }

    #[test]
    fn a_queued_result_points_at_the_command_tool() {
        let result =
            CallToolResult::structured(json!({"operation": "refresh", "count": 1, "queued": true}));
        let finished = finish(&tools(), "radarr_refresh_movie", result);
        assert_eq!(finished.content.len(), 2);
        assert!(
            finished.content[1]
                .as_text()
                .unwrap()
                .text
                .contains("radarr_get_command")
        );
        let plain = CallToolResult::structured(json!({"queued": false}));
        assert_eq!(
            finish(&tools(), "radarr_refresh_movie", plain)
                .content
                .len(),
            1
        );
    }

    #[test]
    fn a_70_kib_success_is_finished_as_a_tool_error() {
        let tools = tools_with(Settings {
            max_response_bytes: 65_536,
            ..SETTINGS
        });
        let result = CallToolResult::structured(json!({"blob": "x".repeat(70 * 1024)}));
        assert_eq!(result.is_error, Some(false));
        let finished = finish(&tools, "radarr_list_movies", result);
        assert_eq!(finished.is_error, Some(true));
        assert!(
            finished.content[0]
                .as_text()
                .unwrap()
                .text
                .starts_with("response_too_large:")
        );
    }
}
