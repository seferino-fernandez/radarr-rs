//! The allowed min/max size bounds for a quality definition.

use crate::models;
use serde::{Deserialize, Serialize};

/// The minimum and maximum size limits a
/// [`QualityDefinitionResource`](crate::models::QualityDefinitionResource)
/// may be configured with.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityDefinitionLimitsResource {
    /// The minimum allowed size.
    pub min: Option<i32>,
    /// The maximum allowed size.
    pub max: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
