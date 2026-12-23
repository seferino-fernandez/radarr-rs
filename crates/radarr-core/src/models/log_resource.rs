//! A single log entry, as returned by the log listing endpoint.

use crate::models;
use serde::{Deserialize, Serialize};

/// One log entry written by Radarr.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogResource {
    /// Radarr's database id for this log entry.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::LogId>,
    /// When the log entry was written.
    pub time: Option<jiff::Timestamp>,
    /// The exception message, if the entry logged an error.
    pub exception: Option<String>,
    /// The exception's type name, if the entry logged an error.
    pub exception_type: Option<String>,
    /// The log entry's severity level.
    pub level: Option<String>,
    /// The name of the logger that wrote this entry.
    pub logger: Option<String>,
    /// The log entry's message text.
    pub message: Option<String>,
    /// The name of the method that wrote this entry.
    pub method: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
