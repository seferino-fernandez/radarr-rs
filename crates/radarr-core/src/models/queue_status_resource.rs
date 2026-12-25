//! Aggregate counts summarizing the download queue.

use crate::models;
use serde::{Deserialize, Serialize};

/// A summary of the download queue's size and health.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueStatusResource {
    /// Radarr's database id for this status snapshot.
    pub id: Option<i32>,
    /// The total number of items in the queue.
    pub total_count: Option<i32>,
    /// The number of items matched to a movie.
    pub count: Option<i32>,
    /// The number of items not matched to a movie.
    pub unknown_count: Option<i32>,
    /// Whether any item matched to a movie has an error.
    pub errors: Option<bool>,
    /// Whether any item matched to a movie has a warning.
    pub warnings: Option<bool>,
    /// Whether any item not matched to a movie has an error.
    pub unknown_errors: Option<bool>,
    /// Whether any item not matched to a movie has a warning.
    pub unknown_warnings: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
