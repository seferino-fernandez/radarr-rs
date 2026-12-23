//! The changelog entries for an available update.

use crate::models;
use serde::{Deserialize, Serialize};

/// The new features and fixes included in an [`UpdateResource`](crate::models::UpdateResource).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateChanges {
    /// New features and improvements.
    pub new: Option<Vec<String>>,
    /// Bug fixes.
    pub fixed: Option<Vec<String>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
