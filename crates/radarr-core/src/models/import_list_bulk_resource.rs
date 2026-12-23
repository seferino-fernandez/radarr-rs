//! Bulk-edit envelope for applying the same settings to several import
//! lists at once.

use crate::models;
use serde::{Deserialize, Serialize};

/// A bulk edit applied to the import lists identified by [`ids`](Self::ids).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportListBulkResource {
    /// The ids of the import lists to edit.
    pub ids: Option<Vec<models::ImportListId>>,
    /// The tag ids to apply, per [`apply_tags`](Self::apply_tags).
    pub tags: Option<Vec<models::TagId>>,
    /// How to combine [`tags`](Self::tags) with each import list's existing tags.
    pub apply_tags: Option<models::ApplyTags>,
    /// Enable or disable the import lists.
    pub enabled: Option<bool>,
    /// Enable or disable automatic addition of movies from the import lists.
    pub enable_auto: Option<bool>,
    /// The root folder to set for movies added from these import lists.
    pub root_folder_path: Option<String>,
    /// The quality profile id to set for movies added from these import lists.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub quality_profile_id: Option<models::QualityProfileId>,
    /// The minimum availability to set for movies added from these import
    /// lists.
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
