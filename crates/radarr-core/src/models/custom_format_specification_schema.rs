//! A single condition used by a custom format.

use crate::models;
use serde::{Deserialize, Serialize};

/// One specification (condition) that a custom format evaluates against a
/// release.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFormatSpecificationSchema {
    /// Radarr's database id for this specification.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::SpecificationId>,
    /// The specification's display name.
    pub name: Option<String>,
    /// The internal implementation identifier for this specification type.
    pub implementation: Option<String>,
    /// A human-readable name for the implementation.
    pub implementation_name: Option<String>,
    /// A link to further documentation about this specification.
    pub info_link: Option<String>,
    /// Invert the match result for this specification.
    pub negate: Option<bool>,
    /// This specification must match for the custom format to apply.
    pub required: Option<bool>,
    /// The configuration fields for this specification.
    pub fields: Option<Vec<models::Field>>,
    /// Preset variants of this specification offered by the UI.
    pub presets: Option<Vec<CustomFormatSpecificationSchema>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
