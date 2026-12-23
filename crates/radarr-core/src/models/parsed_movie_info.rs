//! Movie info extracted by parsing a release title.

use crate::models;
use serde::{Deserialize, Serialize};

/// The movie details Radarr's parser extracts from a release title or
/// file name.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedMovieInfo {
    /// The candidate movie titles parsed from the release.
    pub movie_titles: Option<Vec<String>>,
    /// The title in its original language, if parsed.
    pub original_title: Option<String>,
    /// The full release title as parsed.
    pub release_title: Option<String>,
    /// A simplified version of the release title.
    pub simple_release_title: Option<String>,
    /// The quality parsed from the release title.
    pub quality: Option<models::QualityModel>,
    /// The languages parsed from the release title.
    pub languages: Option<Vec<models::Language>>,
    /// The release group parsed from the title.
    pub release_group: Option<String>,
    /// The release hash parsed from the title, when present.
    pub release_hash: Option<String>,
    /// The edition parsed from the title (e.g. "Extended Cut").
    pub edition: Option<String>,
    /// The release year parsed from the title.
    pub year: Option<i32>,
    /// The IMDB id parsed from the title, when present.
    pub imdb_id: Option<String>,
    /// The TMDB id parsed from the title, when present.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub tmdb_id: Option<models::TmdbId>,
    /// Hardcoded subtitle languages detected in the release.
    pub hardcoded_subs: Option<String>,
    /// The primary movie title chosen from [`Self::movie_titles`].
    pub movie_title: Option<String>,
    /// The primary movie title in its original form.
    pub primary_movie_title: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
