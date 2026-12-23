//! A custom format: a scoring rule matched against releases.

use crate::models;
use serde::{Deserialize, Serialize};

/// A named custom format made up of one or more specifications.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFormatResource {
    /// Radarr's database id for this custom format.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::CustomFormatId>,
    /// The custom format's display name.
    pub name: Option<String>,
    /// Include this custom format's name when renaming files.
    pub include_custom_format_when_renaming: Option<bool>,
    /// The conditions a release must match for this custom format to apply.
    pub specifications: Option<Vec<models::CustomFormatSpecificationSchema>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
