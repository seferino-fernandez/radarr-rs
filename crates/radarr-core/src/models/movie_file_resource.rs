//! A movie file that has been imported into the library.

use crate::models;
use serde::{Deserialize, Serialize};

/// A single downloaded and imported movie file on disk.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieFileResource {
    /// Radarr's database id for this movie file.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::MovieFileId>,
    /// The id of the movie this file belongs to.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub movie_id: Option<models::MovieId>,
    /// The file's path relative to the movie's folder.
    pub relative_path: Option<String>,
    /// The file's full path on disk.
    pub path: Option<String>,
    /// The file size, in bytes.
    pub size: Option<i64>,
    /// When the file was added to Radarr.
    pub date_added: Option<jiff::Timestamp>,
    /// The scene release name the file was imported from.
    pub scene_name: Option<String>,
    /// The release group that produced the file.
    pub release_group: Option<String>,
    /// The edition string parsed from the release (e.g. "Director's Cut").
    pub edition: Option<String>,
    /// The languages present in the file.
    pub languages: Option<Vec<models::Language>>,
    /// The file's quality.
    pub quality: Option<models::QualityModel>,
    /// The custom formats matched against this file.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The total custom format score for this file.
    pub custom_format_score: Option<i32>,
    /// The indexer flags recorded for this file.
    pub indexer_flags: Option<i32>,
    /// Technical media info extracted from the file.
    pub media_info: Option<models::MediaInfoResource>,
    /// The file's original path before it was imported/renamed.
    pub original_file_path: Option<String>,
    /// The file's quality does not meet the movie's quality cutoff.
    pub quality_cutoff_not_met: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
