//! Global metadata settings.

use crate::models;
use serde::{Deserialize, Serialize};

/// Radarr's metadata-related settings.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataConfigResource {
    /// Radarr's database id for this settings record.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ConfigId>,
    /// The country whose certification/rating scheme is used.
    pub certification_country: Option<models::TmdbCountryCode>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
