//! A single quality's size limits and cutoff weight.

use crate::models;
use serde::{Deserialize, Serialize};

/// The size and ordering settings Radarr applies to one quality.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityDefinitionResource {
    /// Radarr's database id for this quality definition.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::QualityDefinitionId>,
    /// The quality this definition applies to.
    pub quality: Option<models::Quality>,
    /// The definition's display title.
    pub title: Option<String>,
    /// The quality's relative ranking weight.
    pub weight: Option<i32>,
    /// The minimum allowed file size for this quality.
    pub min_size: Option<f64>,
    /// The maximum allowed file size for this quality.
    pub max_size: Option<f64>,
    /// The preferred file size for this quality.
    pub preferred_size: Option<f64>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
