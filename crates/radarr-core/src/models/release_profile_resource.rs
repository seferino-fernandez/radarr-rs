//! A release profile: required and ignored terms applied to releases.

use crate::models;
use serde::{Deserialize, Serialize};

/// A named set of required/ignored terms used to filter releases.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseProfileResource {
    /// Radarr's database id for this release profile.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ReleaseProfileId>,
    /// The profile's display name.
    pub name: Option<String>,
    /// Whether this profile is applied.
    pub enabled: Option<bool>,
    /// Terms a release must contain to be accepted.
    pub required: Option<serde_json::Value>,
    /// Terms that cause a release to be rejected.
    pub ignored: Option<serde_json::Value>,
    /// Restrict this profile to a single indexer, if set.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub indexer_id: Option<models::IndexerId>,
    /// Restrict this profile to movies with any of these tag ids.
    pub tags: Option<Vec<models::TagId>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
