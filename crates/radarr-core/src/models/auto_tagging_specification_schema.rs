//! A single condition used by an auto-tagging rule.

use crate::models;
use serde::{Deserialize, Serialize};

/// One specification (condition) that an auto-tagging rule evaluates
/// against a movie.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoTaggingSpecificationSchema {
    /// Radarr's database id for this specification.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::SpecificationId>,
    /// The specification's display name.
    pub name: Option<String>,
    /// The internal implementation identifier for this specification type.
    pub implementation: Option<String>,
    /// A human-readable name for the implementation.
    pub implementation_name: Option<String>,
    /// Invert the match result for this specification.
    pub negate: Option<bool>,
    /// This specification must match for the rule to apply.
    pub required: Option<bool>,
    /// The configuration fields for this specification.
    pub fields: Option<Vec<models::Field>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
