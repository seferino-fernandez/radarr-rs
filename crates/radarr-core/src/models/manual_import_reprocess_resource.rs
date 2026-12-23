//! A manual import candidate re-evaluated after the user overrides its
//! metadata (movie, quality, languages, etc.).

use crate::models;
use serde::{Deserialize, Serialize};

/// A manual import candidate file, re-evaluated with user-supplied
/// overrides.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualImportReprocessResource {
    /// Radarr's id for this manual import candidate.
    pub id: Option<i32>,
    /// The file's full path on disk.
    pub path: Option<String>,
    /// The id of the movie this file is being imported to.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub movie_id: Option<models::MovieId>,
    /// The movie this file is being imported to.
    pub movie: Option<models::MovieResource>,
    /// The quality assigned to this file.
    pub quality: Option<models::QualityModel>,
    /// The languages assigned to this file.
    pub languages: Option<Vec<models::Language>>,
    /// The release group parsed from the file name.
    pub release_group: Option<String>,
    /// The download client's id for the associated download.
    pub download_id: Option<String>,
    /// The custom formats matched against this file.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The total custom format score for this file.
    pub custom_format_score: Option<i32>,
    /// The indexer flags associated with the release this file came from.
    pub indexer_flags: Option<i32>,
    /// The reasons this file would be rejected, if any.
    pub rejections: Option<Vec<models::ImportRejectionResource>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
