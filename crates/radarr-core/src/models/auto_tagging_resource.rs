//! Rules that automatically apply tags to movies matching a specification.

use crate::models;
use serde::{Deserialize, Serialize};

/// An auto-tagging rule: a named set of specifications and the tags to
/// apply when they match.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoTaggingResource {
    /// Radarr's database id for this auto-tagging rule.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::AutoTaggingId>,
    /// The rule's display name.
    pub name: Option<String>,
    /// Remove the associated tags automatically when a movie no longer
    /// matches the specifications.
    pub remove_tags_automatically: Option<bool>,
    /// The ids of the tags applied when the specifications match.
    pub tags: Option<Vec<models::TagId>>,
    /// The conditions a movie must satisfy for the rule to apply.
    pub specifications: Option<Vec<models::AutoTaggingSpecificationSchema>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
