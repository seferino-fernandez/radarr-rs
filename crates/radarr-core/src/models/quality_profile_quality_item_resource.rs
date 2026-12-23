//! A quality entry (or group of qualities) within a quality profile.

use crate::models;
use serde::{Deserialize, Serialize};

/// One row of a quality profile's allowed qualities: a single quality or a named group.
///
/// A group holds its qualities in [`Self::items`].
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityProfileQualityItemResource {
    /// Radarr's database id for this entry.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ProfileItemId>,
    /// The group's display name, when this entry is a group.
    pub name: Option<String>,
    /// The quality this entry represents, when it is not a group.
    pub quality: Option<models::Quality>,
    /// The qualities nested under this group entry.
    pub items: Option<Vec<QualityProfileQualityItemResource>>,
    /// This quality (or group) is allowed by the profile.
    pub allowed: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
