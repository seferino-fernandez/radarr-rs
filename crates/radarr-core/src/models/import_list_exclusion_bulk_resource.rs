//! Bulk-delete envelope for import list exclusions.

use crate::models;
use serde::{Deserialize, Serialize};

/// A bulk delete of the import list exclusions identified by
/// [`ids`](Self::ids).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportListExclusionBulkResource {
    /// The ids of the import list exclusions to delete.
    pub ids: Option<Vec<models::ImportListExclusionId>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
