//! A candidate file found during a manual import scan, with Radarr's
//! best-guess metadata and any rejection reasons.

use crate::models;
use serde::{Deserialize, Serialize};

/// A file found while scanning a folder for manual import.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualImportResource {
    /// Radarr's id for this manual import candidate.
    pub id: Option<i32>,
    /// The file's full path on disk.
    pub path: Option<String>,
    /// The file's path relative to the scanned folder.
    pub relative_path: Option<String>,
    /// The name of the folder the file was found in.
    pub folder_name: Option<String>,
    /// The file's name.
    pub name: Option<String>,
    /// The file's size, in bytes.
    pub size: Option<i64>,
    /// The movie Radarr matched this file to.
    pub movie: Option<models::MovieResource>,
    /// The id of the movie file this candidate would replace, if any.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub movie_file_id: Option<models::MovieFileId>,
    /// The release group parsed from the file name.
    pub release_group: Option<String>,
    /// The quality Radarr parsed from the file.
    pub quality: Option<models::QualityModel>,
    /// The languages Radarr parsed from the file.
    pub languages: Option<Vec<models::Language>>,
    /// The relative weight of the parsed quality, used for comparison.
    pub quality_weight: Option<i32>,
    /// The download client's id for the associated download, if this file came
    /// from one.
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
