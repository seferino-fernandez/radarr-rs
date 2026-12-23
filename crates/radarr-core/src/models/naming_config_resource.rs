//! File and folder naming settings for movies.

use crate::models;
use serde::{Deserialize, Serialize};

/// Radarr's file and folder naming settings.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamingConfigResource {
    /// Radarr's database id for this settings record.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ConfigId>,
    /// Rename movie files to match [`Self::standard_movie_format`].
    pub rename_movies: Option<bool>,
    /// Replace characters that are illegal in file names.
    pub replace_illegal_characters: Option<bool>,
    /// How colons are replaced in generated names.
    pub colon_replacement_format: Option<models::ColonReplacementFormat>,
    /// The naming format applied to movie files.
    pub standard_movie_format: Option<String>,
    /// The naming format applied to movie folders.
    pub movie_folder_format: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
