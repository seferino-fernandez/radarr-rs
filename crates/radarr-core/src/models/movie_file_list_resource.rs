//! Bulk-edit payload for updating movie file metadata.

use crate::models;
use serde::{Deserialize, Serialize};

/// Fields to apply to a set of movie files in a single bulk-edit request.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieFileListResource {
    /// The ids of the movie files to edit.
    pub movie_file_ids: Option<Vec<models::MovieFileId>>,
    /// The languages to apply to the files.
    pub languages: Option<Vec<models::Language>>,
    /// The quality to apply to the files.
    pub quality: Option<models::QualityModel>,
    /// The edition string to apply.
    pub edition: Option<String>,
    /// The release group to apply.
    pub release_group: Option<String>,
    /// The scene name to apply.
    pub scene_name: Option<String>,
    /// The indexer flags to apply.
    pub indexer_flags: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
