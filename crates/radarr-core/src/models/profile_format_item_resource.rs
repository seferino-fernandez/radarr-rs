//! A single custom format entry within a quality profile.

use crate::models;
use serde::{Deserialize, Serialize};

/// A custom format and the score it contributes within a
/// [`QualityProfileResource`](crate::models::QualityProfileResource).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileFormatItemResource {
    /// Radarr's database id for this entry.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ProfileItemId>,
    /// The id of the custom format.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub format: Option<models::CustomFormatId>,
    /// The custom format's name.
    pub name: Option<String>,
    /// The score this custom format contributes to the profile.
    pub score: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
