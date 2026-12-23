//! A quality profile: which qualities are allowed and how upgrades work.

use crate::models;
use serde::{Deserialize, Serialize};

/// A named set of allowed qualities, upgrade rules, and custom format
/// scoring, assignable to movies.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityProfileResource {
    /// Radarr's database id for this quality profile.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::QualityProfileId>,
    /// The profile's display name.
    pub name: Option<String>,
    /// Movies may be upgraded to a better quality within this profile.
    pub upgrade_allowed: Option<bool>,
    /// The id of the quality at which upgrades stop.
    pub cutoff: Option<i32>,
    /// The qualities and quality groups allowed by this profile, in ranked
    /// order.
    pub items: Option<Vec<models::QualityProfileQualityItemResource>>,
    /// The minimum custom format score a release must have to be grabbed.
    pub min_format_score: Option<i32>,
    /// The custom format score at which upgrades stop.
    pub cutoff_format_score: Option<i32>,
    /// The minimum custom format score improvement required to upgrade a
    /// release.
    pub min_upgrade_format_score: Option<i32>,
    /// The custom formats scored by this profile.
    pub format_items: Option<Vec<models::ProfileFormatItemResource>>,
    /// The single language this profile matches releases against.
    pub language: Option<models::Language>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
