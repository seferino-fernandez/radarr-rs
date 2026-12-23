//! A status/warning message attached to a tracked download.

use crate::models;
use serde::{Deserialize, Serialize};

/// A titled group of human-readable messages describing a tracked
/// download's status or warnings.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedDownloadStatusMessage {
    /// The message group's title.
    pub title: Option<String>,
    /// The individual messages in this group.
    pub messages: Option<Vec<String>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
