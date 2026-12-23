//! Request body for bulk-updating custom formats.

use crate::models;
use serde::{Deserialize, Serialize};

/// Settings applied in bulk to one or more custom formats.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFormatBulkResource {
    /// The ids of the custom formats to update.
    pub ids: Option<Vec<models::CustomFormatId>>,
    /// Include the custom format name when renaming files.
    pub include_custom_format_when_renaming: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
