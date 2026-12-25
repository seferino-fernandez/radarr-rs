//! Confirmation for destructive tools: stateless sealed MRTR round-trips for
//! MCP 2026-07-28+ clients and synchronous peer form elicitation for legacy
//! MCP 2025-06-18 clients.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use rmcp::RoleServer;
use rmcp::model::{
    CallToolRequestParams, ClientCapabilities, ElicitRequest, ElicitRequestParams, ElicitResult,
    ElicitationAction, ElicitationSchema, InputRequest, InputRequiredResult, JsonObject,
    ProtocolVersion, RequestStateCodec, SealOptions,
};
use rmcp::service::{RequestContext, ServiceError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::error::CANCELLED;

const CONFIRM_KEY: &str = "confirm";
const SEAL_TTL: Duration = Duration::from_secs(300);
const UNAVAILABLE: &str = "confirmation_unavailable: cannot ask for a confirmation";
const INVALID: &str =
    "confirmation_invalid: stale or invalid confirmation state; call the tool again";

/// How many accepted confirmations are remembered; the oldest is forgotten
/// first. A forgotten one can be replayed only until its seal expires.
const CONSUMED_CAPACITY: usize = 4096;

/// The identifier of one confirmation request.
type RequestId = [u8; 16];

/// What a confirmation request seals: its identifier and the hash of the
/// arguments it confirms. The tool name is bound as associated data.
#[derive(Serialize, Deserialize)]
struct SealedState {
    id: RequestId,
    args: String,
}

/// Seals confirmation requests and remembers the ones already spent.
pub(super) struct Confirmations {
    codec: RequestStateCodec,
    consumed: Mutex<ConsumedConfirmations>,
}

impl Confirmations {
    /// Confirmations sealed with a fresh random key, so a state sealed by
    /// another server process never opens here.
    pub(super) fn new() -> Self {
        let mut key = [0_u8; RequestStateCodec::MIN_KEY_LENGTH];
        let (first, second) = key.split_at_mut(16);
        first.copy_from_slice(Uuid::new_v4().as_bytes());
        second.copy_from_slice(Uuid::new_v4().as_bytes());
        Self {
            codec: RequestStateCodec::new_unchecked(key.to_vec()),
            consumed: Mutex::new(ConsumedConfirmations::default()),
        }
    }

    /// Asks the client to confirm running `request`'s tool with `arguments`,
    /// showing the user `message`.
    ///
    /// # Errors
    ///
    /// Returns a tool-error message when the request cannot be built.
    pub(super) fn request(
        &self,
        request: &CallToolRequestParams,
        arguments: &JsonObject,
        message: String,
    ) -> Result<InputRequiredResult, String> {
        let elicitation = InputRequest::Elicitation(ElicitRequest::new(form_params(message)?));
        let state = SealedState {
            id: Uuid::new_v4().into_bytes(),
            args: fingerprint(arguments),
        };
        let options = SealOptions::new()
            .ttl(SEAL_TTL)
            .associated_data(request.name.as_bytes());
        let sealed = self
            .codec
            .seal_json_with(&state, &options)
            .map_err(|error| unavailable(&error))?;
        let input_requests = BTreeMap::from([(CONFIRM_KEY.to_owned(), elicitation)]);
        Ok(InputRequiredResult::new(Some(input_requests), Some(sealed)))
    }

    /// Checks that `sealed` confirms `request`'s tool with `arguments` and
    /// that the client accepted. An accepted confirmation is spent; a
    /// declined one can be answered again.
    ///
    /// # Errors
    ///
    /// Returns the tool-error message of an invalid, declined or replayed
    /// confirmation.
    pub(super) fn verify(
        &self,
        sealed: &str,
        request: &CallToolRequestParams,
        arguments: &JsonObject,
    ) -> Result<(), String> {
        let state = self
            .codec
            .open_json_with::<SealedState>(sealed, request.name.as_bytes())
            .map_err(|_error| INVALID.to_owned())?;
        if state.args != fingerprint(arguments) {
            return Err(
                "confirmation_invalid: arguments changed between confirmation rounds".to_owned(),
            );
        }
        verdict(request).map_err(|reason| format!("confirmation_declined: {reason}"))?;
        // A panic while holding the lock leaves the set consistent, so a
        // poisoned lock is still usable.
        let fresh = self
            .consumed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .consume(state.id);
        if fresh {
            Ok(())
        } else {
            Err(
                "confirmation_replayed: this confirmation was already used; call the tool again"
                    .to_owned(),
            )
        }
    }
}

/// The message a confirmation shows: the `question`, a blank line, then the
/// tool name and the `arguments` as the client sent them.
///
/// The arguments are compact JSON, whose escapes keep them on one line, so no
/// value can pass for another part of the message. They can hold secrets: the
/// message goes to the client and is never logged.
pub(super) fn confirmation_message(
    question: &str,
    tool_name: &str,
    arguments: &JsonObject,
) -> String {
    format!(
        "{question}\n\n{tool_name} {}",
        Value::Object(arguments.clone())
    )
}

/// Logs why a confirmation cannot be asked and returns the tool-error message
/// for it. The `error` comes from building the form or sealing its state, and
/// neither holds an argument.
fn unavailable(error: &dyn std::fmt::Display) -> String {
    tracing::warn!(%error, "cannot ask for a confirmation");
    UNAVAILABLE.to_owned()
}

/// Builds the form-elicitation parameters asking the user to confirm the call
/// `message` describes.
fn form_params(message: String) -> Result<ElicitRequestParams, String> {
    let requested_schema = ElicitationSchema::builder()
        .required_bool_with(CONFIRM_KEY, |builder| {
            builder
                .title("Confirm")
                .description("Run the tool call the message shows.")
        })
        .build()
        .map_err(|error| unavailable(&error))?;
    Ok(ElicitRequestParams::FormElicitationParams {
        meta: None,
        message,
        requested_schema,
    })
}

/// Sends `message` as a synchronous form elicitation to the legacy
/// `2025-06-18` client of `context` and validates that it accepted with
/// `confirm == true`.
///
/// # Errors
///
/// Returns [`CANCELLED`] when the client cancels the call meanwhile, whatever
/// it answers, and a `confirmation_declined:` tool-error message when the
/// client declines, cancels the form, leaves `confirm` false, times out or
/// errors.
pub(super) async fn elicit_legacy(
    message: String,
    context: &RequestContext<RoleServer>,
) -> Result<(), String> {
    let params = form_params(message)?;
    let answer = context
        .peer
        .create_elicitation_with_timeout(params, Some(SEAL_TTL));
    let result = tokio::select! {
        biased;
        () = context.ct.cancelled() => return Err(CANCELLED.to_owned()),
        result = answer => result.map_err(|error| map_elicit_error(&error))?,
    };
    elicit_verdict(&result).map_err(|reason| format!("confirmation_declined: {reason}"))
}

/// Logs why a peer elicitation failed and maps it into a
/// `confirmation_declined:` tool-error message.
///
/// The log leaves out the text a client wrote, which may quote the arguments
/// the form shows.
fn map_elicit_error(error: &ServiceError) -> String {
    let reason = if matches!(error, ServiceError::Timeout { .. }) {
        "confirmation timed out"
    } else {
        "confirmation elicitation failed"
    };
    if let ServiceError::McpError(refusal) = error {
        tracing::warn!(code = refusal.code.0, "the client refused the confirmation");
    } else if matches!(error, ServiceError::Cancelled { .. }) {
        tracing::warn!("the client cancelled the confirmation");
    } else {
        tracing::warn!(%error, "the confirmation failed");
    }
    format!("confirmation_declined: {reason}")
}

/// Whether the client's answer confirms the operation, or why not.
fn verdict(request: &CallToolRequestParams) -> Result<(), &'static str> {
    let response = request
        .input_responses
        .as_ref()
        .and_then(|responses| responses.get(CONFIRM_KEY))
        .cloned()
        .ok_or("missing confirmation response")?;
    let elicitation = serde_json::from_value::<ElicitResult>(response)
        .map_err(|_error| "invalid confirmation response")?;
    elicit_verdict(&elicitation)
}

/// Checks an [`ElicitResult`] for `Accept` with `confirm == true`.
fn elicit_verdict(elicitation: &ElicitResult) -> Result<(), &'static str> {
    let confirmed = elicitation
        .content
        .as_ref()
        .and_then(|content| content.get(CONFIRM_KEY))
        .and_then(Value::as_bool)
        == Some(true);
    match elicitation.action {
        ElicitationAction::Accept if confirmed => Ok(()),
        ElicitationAction::Accept => Err("the accept response did not confirm the operation"),
        ElicitationAction::Decline => Err("the client declined"),
        ElicitationAction::Cancel => Err("the client cancelled"),
        _ => Err("the client returned an unsupported action"),
    }
}

/// The confirmation requests already accepted once, capped at
/// [`CONSUMED_CAPACITY`].
#[derive(Default)]
pub(super) struct ConsumedConfirmations {
    ids: HashSet<RequestId>,
    order: VecDeque<RequestId>,
}

impl ConsumedConfirmations {
    /// Spends `id`; false when it was already spent.
    fn consume(&mut self, id: RequestId) -> bool {
        if !self.ids.insert(id) {
            return false;
        }
        self.order.push_back(id);
        if self.order.len() > CONSUMED_CAPACITY
            && let Some(oldest) = self.order.pop_front()
        {
            self.ids.remove(&oldest);
        }
        true
    }
}

/// How the connected client can confirm a destructive tool call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ConfirmationChannel {
    /// MCP 2026-07-28+ client with form elicitation: stateless sealed MRTR.
    Mrtr,
    /// Legacy MCP 2025-06-18 client (`>= 2025-06-18 && < 2026-07-28`) with
    /// form elicitation: synchronous peer `elicitation/create`.
    LegacyElicitation,
    /// Client cannot confirm via form elicitation.
    None,
}

/// Which confirmation channel the client in `context` supports.
pub(super) fn confirmation_channel(context: &RequestContext<RoleServer>) -> ConfirmationChannel {
    channel_for(context.protocol_version(), context.client_capabilities())
}

/// Which confirmation channel a client speaking `protocol` with `capabilities`
/// supports: form elicitation (also declared by a bare `elicitation: {}`) on
/// 2026-07-28+ uses MRTR, on 2025-06-18 through before 2026-07-28 uses legacy
/// peer elicitation, and earlier or non-form clients cannot confirm.
fn channel_for(
    protocol: Option<ProtocolVersion>,
    capabilities: Option<ClientCapabilities>,
) -> ConfirmationChannel {
    let supports_form = capabilities
        .and_then(|capabilities| capabilities.elicitation)
        .is_some_and(|elicitation| {
            elicitation.form.is_some() || (elicitation.form.is_none() && elicitation.url.is_none())
        });
    if !supports_form {
        return ConfirmationChannel::None;
    }
    let Some(version) = protocol else {
        return ConfirmationChannel::None;
    };
    if version >= ProtocolVersion::V_2026_07_28 {
        ConfirmationChannel::Mrtr
    } else if version >= ProtocolVersion::V_2025_06_18 {
        ConfirmationChannel::LegacyElicitation
    } else {
        ConfirmationChannel::None
    }
}

/// The SHA-256 of the canonical arguments: with every object's keys sorted,
/// equal arguments serialize to equal bytes in whatever order a client sends
/// them.
fn fingerprint(arguments: &JsonObject) -> String {
    let mut canonical = Value::Object(arguments.clone());
    canonical.sort_all_objects();
    let encoded = serde_json::to_vec(&canonical).unwrap_or_default();
    Sha256::digest(encoded)
        .iter()
        .flat_map(|byte| [byte / 16, byte % 16])
        .filter_map(|nibble| char::from_digit(u32::from(nibble), 16))
        .collect()
}

#[cfg(test)]
mod tests {
    use rmcp::ErrorData;

    use super::*;
    use crate::tools::test_support::logged;
    use serde_json::json;

    fn request(name: &'static str, response: Value) -> CallToolRequestParams {
        CallToolRequestParams::new(name)
            .with_input_responses(BTreeMap::from([(CONFIRM_KEY.to_owned(), response)]))
    }

    fn accept() -> Value {
        json!({"action": "accept", "content": {"confirm": true}})
    }

    fn arguments(id: i32) -> JsonObject {
        json!({"id": id}).as_object().unwrap().clone()
    }

    fn sealed_for(
        confirmations: &Confirmations,
        request: &CallToolRequestParams,
        arguments: &JsonObject,
    ) -> String {
        confirmations
            .request(request, arguments, "Delete movie 7?".to_owned())
            .unwrap()
            .request_state
            .unwrap()
    }

    #[test]
    fn an_accepted_confirmation_verifies_once() {
        let confirmations = Confirmations::new();
        let request = request("radarr_delete_movie", accept());
        let sealed = sealed_for(&confirmations, &request, &arguments(7));

        assert_eq!(
            confirmations.verify(&sealed, &request, &arguments(7)),
            Ok(())
        );
        let replayed = confirmations
            .verify(&sealed, &request, &arguments(7))
            .unwrap_err();
        assert!(replayed.starts_with("confirmation_replayed:"), "{replayed}");
    }

    #[test]
    fn a_declined_answer_does_not_spend_the_confirmation() {
        let confirmations = Confirmations::new();
        let declined = request("radarr_delete_movie", json!({"action": "decline"}));
        let sealed = sealed_for(&confirmations, &declined, &arguments(7));
        let error = confirmations
            .verify(&sealed, &declined, &arguments(7))
            .unwrap_err();
        assert_eq!(error, "confirmation_declined: the client declined");

        let accepted = request("radarr_delete_movie", accept());
        assert_eq!(
            confirmations.verify(&sealed, &accepted, &arguments(7)),
            Ok(())
        );
    }

    #[test]
    fn unconfirmed_answers_are_declined_with_their_action() {
        let confirmations = Confirmations::new();
        for (response, reason) in [
            (json!({"action": "cancel"}), "cancelled"),
            (
                json!({"action": "accept", "content": {"confirm": false}}),
                "accept",
            ),
            (json!({"action": "accept"}), "accept"),
        ] {
            let request = request("radarr_delete_movie", response);
            let sealed = sealed_for(&confirmations, &request, &arguments(7));
            let error = confirmations
                .verify(&sealed, &request, &arguments(7))
                .unwrap_err();
            assert!(
                error.starts_with("confirmation_declined:") && error.contains(reason),
                "{error}"
            );
        }
    }

    #[test]
    fn a_missing_or_malformed_answer_is_declined() {
        let confirmations = Confirmations::new();
        let unanswered = CallToolRequestParams::new("radarr_delete_movie");
        let sealed = sealed_for(&confirmations, &unanswered, &arguments(7));
        assert_eq!(
            confirmations.verify(&sealed, &unanswered, &arguments(7)),
            Err("confirmation_declined: missing confirmation response".to_owned())
        );
        let malformed = request("radarr_delete_movie", json!("yes"));
        assert_eq!(
            confirmations.verify(&sealed, &malformed, &arguments(7)),
            Err("confirmation_declined: invalid confirmation response".to_owned())
        );
    }

    #[test]
    fn tampered_or_foreign_state_is_rejected() {
        let confirmations = Confirmations::new();
        let request = request("radarr_delete_movie", accept());
        let mut sealed = sealed_for(&confirmations, &request, &arguments(7));
        let foreign = sealed_for(&Confirmations::new(), &request, &arguments(7));
        assert_eq!(
            confirmations.verify(&foreign, &request, &arguments(7)),
            Err(INVALID.to_owned())
        );
        sealed.push('x');
        assert_eq!(
            confirmations.verify(&sealed, &request, &arguments(7)),
            Err(INVALID.to_owned())
        );
    }

    #[test]
    fn state_sealed_for_a_different_tool_is_rejected() {
        let confirmations = Confirmations::new();
        let sealed = sealed_for(
            &confirmations,
            &request("radarr_delete_movie", accept()),
            &arguments(7),
        );
        assert_eq!(
            confirmations.verify(
                &sealed,
                &request("radarr_delete_tag", accept()),
                &arguments(7)
            ),
            Err(INVALID.to_owned())
        );
    }

    #[test]
    fn changed_arguments_are_rejected() {
        let confirmations = Confirmations::new();
        let request = request("radarr_delete_movie", accept());
        let sealed = sealed_for(&confirmations, &request, &arguments(7));
        assert_eq!(
            confirmations.verify(&sealed, &request, &arguments(8)),
            Err("confirmation_invalid: arguments changed between confirmation rounds".to_owned())
        );
    }

    #[test]
    fn the_fingerprint_is_the_sha256_hex_of_the_sorted_arguments() {
        assert_eq!(
            fingerprint(&arguments(7)),
            "a3c90e3b7448d23d9eacebd0ebf15cae100e21f9b2c688f3f9d238edcd26d67f"
        );
    }

    #[test]
    fn the_fingerprint_ignores_the_order_of_the_keys() {
        let arguments = |value: Value| value.as_object().unwrap().clone();
        assert_eq!(
            fingerprint(&arguments(
                json!({"id": 7, "resource": {"path": "/a", "name": "b"}})
            )),
            fingerprint(&arguments(
                json!({"resource": {"name": "b", "path": "/a"}, "id": 7})
            ))
        );
    }

    #[test]
    fn channel_selects_mrtr_for_modern_and_legacy_elicitation_for_2025_06_18_clients() {
        let capabilities = |value: Value| Some(serde_json::from_value(value).unwrap());
        let modern = Some(ProtocolVersion::V_2026_07_28);
        let legacy_nov = Some(ProtocolVersion::V_2025_11_25);
        let legacy_jun = Some(ProtocolVersion::V_2025_06_18);
        let older = Some(ProtocolVersion::V_2025_03_26);
        for (protocol, declared, expected) in [
            (
                modern.clone(),
                json!({"elicitation": {"form": {}}}),
                ConfirmationChannel::Mrtr,
            ),
            (
                modern.clone(),
                json!({"elicitation": {}}),
                ConfirmationChannel::Mrtr,
            ),
            (
                modern.clone(),
                json!({"elicitation": {"url": {}}}),
                ConfirmationChannel::None,
            ),
            (modern.clone(), json!({}), ConfirmationChannel::None),
            (
                legacy_nov.clone(),
                json!({"elicitation": {"form": {}}}),
                ConfirmationChannel::LegacyElicitation,
            ),
            (
                legacy_nov.clone(),
                json!({"elicitation": {}}),
                ConfirmationChannel::LegacyElicitation,
            ),
            (
                legacy_nov,
                json!({"elicitation": {"url": {}}}),
                ConfirmationChannel::None,
            ),
            (
                legacy_jun.clone(),
                json!({"elicitation": {"form": {}}}),
                ConfirmationChannel::LegacyElicitation,
            ),
            (
                legacy_jun.clone(),
                json!({"elicitation": {}}),
                ConfirmationChannel::LegacyElicitation,
            ),
            (legacy_jun, json!({}), ConfirmationChannel::None),
            (
                older,
                json!({"elicitation": {"form": {}}}),
                ConfirmationChannel::None,
            ),
            (
                None,
                json!({"elicitation": {"form": {}}}),
                ConfirmationChannel::None,
            ),
        ] {
            assert_eq!(
                channel_for(protocol.clone(), capabilities(declared.clone())),
                expected,
                "{protocol:?} {declared}"
            );
        }
        assert_eq!(channel_for(modern, None), ConfirmationChannel::None);
    }

    #[test]
    fn the_request_shows_the_message_and_asks_for_one_required_boolean() {
        let confirmations = Confirmations::new();
        let request = CallToolRequestParams::new("radarr_delete_movie");
        let result = confirmations
            .request(&request, &arguments(7), "Delete movie 7?".to_owned())
            .unwrap();
        let value = serde_json::to_value(&result).unwrap();
        let input = &value["inputRequests"]["confirm"];
        assert_eq!(input["method"], "elicitation/create");
        assert_eq!(input["params"]["message"], "Delete movie 7?");
        let schema = &input["params"]["requestedSchema"];
        assert_eq!(schema["required"], json!(["confirm"]));
        assert_eq!(
            schema["properties"]["confirm"],
            json!({
                "type": "boolean",
                "title": "Confirm",
                "description": "Run the tool call the message shows."
            })
        );
    }

    #[test]
    fn an_argument_cannot_add_a_line_to_the_message() {
        let arguments = json!({"name": "Backup\n\nradarr_ping {}"});
        let message = confirmation_message(
            "Run it?",
            "radarr_run_command",
            arguments.as_object().unwrap(),
        );
        assert_eq!(
            message,
            r#"Run it?

radarr_run_command {"name":"Backup\n\nradarr_ping {}"}"#
        );
    }

    fn id(index: usize) -> RequestId {
        let mut id = [0_u8; 16];
        id[..8].copy_from_slice(&index.to_le_bytes());
        id
    }

    #[test]
    fn the_first_spend_of_an_id_succeeds_and_later_ones_fail() {
        let mut consumed = ConsumedConfirmations::default();
        assert!(consumed.consume(id(1)));
        assert!(!consumed.consume(id(1)));
        assert!(consumed.consume(id(2)));
    }

    #[tokio::test]
    async fn a_confirmation_that_cannot_be_asked_is_logged_with_its_cause() {
        let (message, log) = logged(async { unavailable(&"no form") }).await;
        assert!(
            message.starts_with("confirmation_unavailable:"),
            "{message}"
        );
        assert!(log.contains("WARN") && log.contains("no form"), "{log}");
    }

    #[tokio::test]
    async fn elicit_errors_are_logged_and_map_to_confirmation_declined() {
        for (error, message, cause) in [
            (
                ServiceError::Timeout { timeout: SEAL_TTL },
                "confirmation_declined: confirmation timed out",
                "request timeout after",
            ),
            (
                ServiceError::TransportClosed,
                "confirmation_declined: confirmation elicitation failed",
                "Transport closed",
            ),
            (
                ServiceError::McpError(ErrorData::internal_error(
                    "cannot show SENTINEL",
                    Some(json!("SENTINEL")),
                )),
                "confirmation_declined: confirmation elicitation failed",
                "-32603",
            ),
            (
                ServiceError::Cancelled {
                    reason: Some("SENTINEL".to_owned()),
                },
                "confirmation_declined: confirmation elicitation failed",
                "the client cancelled the confirmation",
            ),
        ] {
            let (mapped, log) = logged(async { map_elicit_error(&error) }).await;
            assert_eq!(mapped, message);
            assert!(log.contains("WARN") && log.contains(cause), "{log}");
            assert!(!log.contains("SENTINEL"), "{log}");
        }
    }

    #[test]
    fn the_4097th_distinct_id_evicts_the_oldest() {
        let mut consumed = ConsumedConfirmations::default();
        for index in 0..=4096 {
            assert!(consumed.consume(id(index)), "{index}");
        }
        assert!(!consumed.consume(id(1)), "the second-oldest is still spent");
        assert!(!consumed.consume(id(4096)), "the newest is still spent");
        assert!(consumed.consume(id(0)), "the oldest was forgotten");
    }
}
