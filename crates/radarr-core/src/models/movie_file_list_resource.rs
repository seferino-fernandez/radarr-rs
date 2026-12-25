//! The body of a bulk movie file delete.

use crate::models;
use serde::{Deserialize, Serialize};

/// The movie files one bulk delete removes, sent by
/// [`MovieFiles::bulk_delete`](crate::client::MovieFiles::bulk_delete).
///
/// A delete reads only [`movie_file_ids`](Self::movie_file_ids).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieFileListResource {
    /// The ids of the movie files to delete.
    pub movie_file_ids: Option<Vec<models::MovieFileId>>,
    /// The languages of the files.
    pub languages: Option<Vec<models::Language>>,
    /// The quality of the files.
    pub quality: Option<models::QualityModel>,
    /// The edition of the files.
    pub edition: Option<String>,
    /// The release group of the files.
    pub release_group: Option<String>,
    /// The scene name of the files.
    pub scene_name: Option<String>,
    /// The indexer flags of the files.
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
