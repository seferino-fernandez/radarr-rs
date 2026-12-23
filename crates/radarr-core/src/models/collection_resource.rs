//! A TMDB movie collection tracked by Radarr (e.g. a franchise).

use crate::models;
use serde::{Deserialize, Serialize};

/// A movie collection and the settings Radarr uses when adding its movies.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionResource {
    /// Radarr's database id for this collection.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::CollectionId>,
    /// The collection's title.
    pub title: Option<String>,
    /// The title used for sort ordering.
    pub sort_title: Option<String>,
    /// The collection's TMDB id.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub tmdb_id: Option<models::TmdbId>,
    /// Cover and fanart images for the collection.
    pub images: Option<Vec<models::MediaCover>>,
    /// The collection's overview text.
    pub overview: Option<String>,
    /// The collection is monitored for new movies.
    pub monitored: Option<bool>,
    /// The root folder used when movies from this collection are added.
    pub root_folder_path: Option<String>,
    /// The id of the quality profile used when movies from this collection
    /// are added.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub quality_profile_id: Option<models::QualityProfileId>,
    /// Trigger a search when a movie from this collection is added.
    pub search_on_add: Option<bool>,
    /// The minimum availability required before movies from this
    /// collection are added.
    pub minimum_availability: Option<models::MovieStatusType>,
    /// The movies belonging to this collection.
    pub movies: Option<Vec<models::CollectionMovieResource>>,
    /// The number of movies in the collection not yet in the library.
    pub missing_movies: Option<i32>,
    /// The ids of tags applied to movies added from this collection.
    pub tags: Option<Vec<models::TagId>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
