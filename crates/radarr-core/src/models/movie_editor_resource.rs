//! Bulk-edit payload for the movie editor endpoint.

use crate::models;
use serde::{Deserialize, Serialize};

/// Fields to apply to a set of movies in a single bulk-edit request.
///
/// Only the fields present are changed.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieEditorResource {
    /// The ids of the movies to edit.
    pub movie_ids: Option<Vec<models::MovieId>>,
    /// The monitored state to apply.
    pub monitored: Option<bool>,
    /// The quality profile id to apply.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub quality_profile_id: Option<models::QualityProfileId>,
    /// The minimum availability to apply.
    pub minimum_availability: Option<models::MovieStatusType>,
    /// The root folder path to move the movies under.
    pub root_folder_path: Option<String>,
    /// The tag ids to apply, combined per [`Self::apply_tags`].
    pub tags: Option<Vec<models::TagId>>,
    /// How [`Self::tags`] is combined with each movie's existing tags.
    pub apply_tags: Option<models::ApplyTags>,
    /// Move each movie's files to its (possibly new) root folder.
    pub move_files: Option<bool>,
    /// Delete each movie's files as part of the edit.
    pub delete_files: Option<bool>,
    /// Add each movie to the import exclusion list.
    pub add_import_exclusion: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
