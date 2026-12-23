//! A scheduled background task and its execution history.

use crate::models;
use serde::{Deserialize, Serialize};

/// One of Radarr's scheduled background tasks (e.g. RSS sync, backup),
/// along with when it last and will next run.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskResource {
    /// Radarr's database id for this task.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::TaskId>,
    /// The task's display name.
    pub name: Option<String>,
    /// The task's internal identifier.
    pub task_name: Option<String>,
    /// How often this task runs, in minutes.
    pub interval: Option<i32>,
    /// When this task last ran.
    pub last_execution: Option<jiff::Timestamp>,
    /// When this task's last run started.
    pub last_start_time: Option<jiff::Timestamp>,
    /// When this task is next scheduled to run.
    pub next_execution: Option<jiff::Timestamp>,
    /// How long the last run took, formatted as a duration string.
    pub last_duration: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
