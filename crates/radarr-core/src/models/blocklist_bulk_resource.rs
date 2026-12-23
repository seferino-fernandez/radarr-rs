//! Request body for bulk-removing blocklist entries.

use crate::models;
use serde::{Deserialize, Serialize};

/// A set of blocklist entry ids to operate on together.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlocklistBulkResource {
    /// The ids of the blocklist entries.
    pub ids: Option<Vec<models::BlocklistId>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
