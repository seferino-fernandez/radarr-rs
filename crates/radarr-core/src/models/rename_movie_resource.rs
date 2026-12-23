//! A previewed file rename for a movie.

use crate::models;
use serde::{Deserialize, Serialize};

/// One file rename that would be applied by a rename operation, before it
/// is executed.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameMovieResource {
    /// Radarr's database id for this rename entry.
    pub id: Option<i32>,
    /// The id of the movie the file belongs to.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub movie_id: Option<models::MovieId>,
    /// The id of the movie file being renamed.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub movie_file_id: Option<models::MovieFileId>,
    /// The file's current path.
    pub existing_path: Option<String>,
    /// The path the file would be renamed to.
    pub new_path: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
