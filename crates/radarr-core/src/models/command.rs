//! The base metadata shared by all executable commands.

use crate::models;
use serde::{Deserialize, Serialize};

/// Common metadata describing an executable command's behavior and state.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Command {
    /// Push status updates for this command to connected clients.
    pub send_updates_to_client: Option<bool>,
    /// Update the command's scheduled task record on completion.
    pub update_scheduled_task: Option<bool>,
    /// The message shown when the command completes.
    pub completion_message: Option<String>,
    /// The command needs disk access to run.
    pub requires_disk_access: Option<bool>,
    /// Only one instance of this exact command may run at a time.
    pub is_exclusive: Option<bool>,
    /// Only one instance of this command type may run at a time.
    pub is_type_exclusive: Option<bool>,
    /// The command is expected to take a long time to run.
    pub is_long_running: Option<bool>,
    /// The command's name.
    pub name: Option<String>,
    /// The last time this command finished executing.
    pub last_execution_time: Option<jiff::Timestamp>,
    /// The last time this command started executing.
    pub last_start_time: Option<jiff::Timestamp>,
    /// What caused the command to run.
    pub trigger: Option<models::CommandTrigger>,
    /// Suppress log messages while the command runs.
    pub suppress_messages: Option<bool>,
    /// The user agent of the client that queued the command.
    pub client_user_agent: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
