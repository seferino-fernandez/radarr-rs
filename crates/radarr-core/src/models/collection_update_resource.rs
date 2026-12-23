//! Request body for bulk-updating collection settings.

use crate::models;
use serde::{Deserialize, Serialize};

/// Settings applied in bulk to one or more collections.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionUpdateResource {
    /// The ids of the collections to update.
    pub collection_ids: Option<Vec<models::CollectionId>>,
    /// Whether the collections should be monitored.
    pub monitored: Option<bool>,
    /// Whether movies added from these collections should be monitored.
    pub monitor_movies: Option<bool>,
    /// Trigger a search when a movie from these collections is added.
    pub search_on_add: Option<bool>,
    /// The quality profile id to use for movies added from these collections.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub quality_profile_id: Option<models::QualityProfileId>,
    /// The root folder path to use for movies added from these collections.
    pub root_folder_path: Option<String>,
    /// The minimum availability required before movies from these
    /// collections are added.
    pub minimum_availability: Option<models::MovieStatusType>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
