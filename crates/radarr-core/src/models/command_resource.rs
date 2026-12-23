//! A queued or executed command as returned by the command endpoints.

use crate::models;
use serde::{Deserialize, Serialize};

/// The full state of a command, including its execution timeline and
/// result.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandResource {
    /// Radarr's database id for this command.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::CommandId>,
    /// The command's name.
    pub name: Option<String>,
    /// The command's fully qualified command name.
    pub command_name: Option<String>,
    /// The current status message for the command.
    pub message: Option<String>,
    /// The command's parameters and metadata.
    pub body: Option<models::Command>,
    /// The command's scheduling priority.
    pub priority: Option<models::CommandPriority>,
    /// The command's current execution status.
    pub status: Option<models::CommandStatus>,
    /// The outcome of the command once it has finished.
    pub result: Option<models::CommandResult>,
    /// When the command was added to the queue.
    pub queued: Option<jiff::Timestamp>,
    /// When the command started executing.
    pub started: Option<jiff::Timestamp>,
    /// When the command finished executing.
    pub ended: Option<jiff::Timestamp>,
    /// How long the command took to run, formatted as a duration string.
    pub duration: Option<String>,
    /// The exception message, if the command failed.
    pub exception: Option<String>,
    /// What caused the command to run.
    pub trigger: Option<models::CommandTrigger>,
    /// The user agent of the client that queued the command.
    pub client_user_agent: Option<String>,
    /// When the command's status last changed.
    pub state_change_time: Option<jiff::Timestamp>,
    /// Push status updates for this command to connected clients.
    pub send_updates_to_client: Option<bool>,
    /// Update the command's scheduled task record on completion.
    pub update_scheduled_task: Option<bool>,
    /// The last time this command finished executing.
    pub last_execution_time: Option<jiff::Timestamp>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
