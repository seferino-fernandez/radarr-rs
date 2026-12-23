//! Aggregated statistics about a movie's file(s).

use crate::models;
use serde::{Deserialize, Serialize};

/// Summary statistics for a movie's downloaded files, embedded in
/// [`MovieResource`](crate::models::MovieResource).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieStatisticsResource {
    /// The number of files downloaded for this movie.
    pub movie_file_count: Option<i32>,
    /// The total size on disk of this movie's files, in bytes.
    pub size_on_disk: Option<i64>,
    /// The release groups of the movie's files.
    pub release_groups: Option<Vec<String>>,
    /// The qualities of the movie's files.
    pub movie_file_qualities: Option<Vec<models::Quality>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
