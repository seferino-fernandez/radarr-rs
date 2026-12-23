//! Non-video files (subtitles, metadata, etc.) associated with a movie file.

use crate::models;
use serde::{Deserialize, Serialize};

/// An extra file kept alongside a movie's video file.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtraFileResource {
    /// Radarr's database id for this extra file.
    pub id: Option<i32>,
    /// The id of the movie this extra file belongs to.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub movie_id: Option<models::MovieId>,
    /// The id of the movie file this extra file is associated with.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub movie_file_id: Option<models::MovieFileId>,
    /// The file's path relative to the movie's folder.
    pub relative_path: Option<String>,
    /// The file's extension, including the leading dot.
    pub extension: Option<String>,
    /// The language tags embedded in the file name (e.g. for subtitles).
    pub language_tags: Option<Vec<String>>,
    /// The file's title, if any.
    pub title: Option<String>,
    /// What kind of extra file this is.
    pub r#type: Option<models::ExtraFileType>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
