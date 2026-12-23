//! Bulk-operation payload identifying queue items by id.

use crate::models;
use serde::{Deserialize, Serialize};

/// A set of download queue item ids for a bulk queue operation (e.g. bulk
/// remove).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueBulkResource {
    /// The queue item ids to act on.
    pub ids: Option<Vec<models::QueueItemId>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
