//! A movie belonging to a collection, as seen from the collection's view.

use crate::models;
use serde::{Deserialize, Serialize};

/// One movie within a [`models::CollectionResource`].
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionMovieResource {
    /// The movie's TMDB id.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub tmdb_id: Option<models::TmdbId>,
    /// The movie's IMDB id.
    pub imdb_id: Option<String>,
    /// The movie's title.
    pub title: Option<String>,
    /// A normalized form of the title used for matching.
    pub clean_title: Option<String>,
    /// The title used for sort ordering.
    pub sort_title: Option<String>,
    /// The movie's availability status.
    pub status: Option<models::MovieStatusType>,
    /// The movie's plot summary.
    pub overview: Option<String>,
    /// The movie's runtime in minutes.
    pub runtime: Option<i32>,
    /// Cover and fanart images for the movie.
    pub images: Option<Vec<models::MediaCover>>,
    /// The movie's release year.
    pub year: Option<i32>,
    /// The movie's ratings from external sources.
    pub ratings: Option<models::Ratings>,
    /// The movie's genres.
    pub genres: Option<Vec<String>>,
    /// The movie's folder path, if it has been added to the library.
    pub folder: Option<String>,
    /// The movie already exists in the library.
    pub is_existing: Option<bool>,
    /// The movie is excluded from being added via this collection.
    pub is_excluded: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
