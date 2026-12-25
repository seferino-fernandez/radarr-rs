//! A movie's stored metadata record, independent of any library entry.

use crate::models;
use serde::{Deserialize, Serialize};

/// The metadata Radarr stores for a movie, as embedded in a
/// [`models::MovieCollection`]'s
/// [`movies`](models::MovieCollection::movies) list.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieMetadata {
    /// Radarr's database id for this metadata record.
    pub id: Option<i32>,
    /// The movie's TMDB id.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub tmdb_id: Option<models::TmdbId>,
    /// Cover and fanart images for the movie.
    pub images: Option<Vec<models::MediaCover>>,
    /// The movie's genres.
    pub genres: Option<Vec<String>>,
    /// Keywords associated with the movie.
    pub keywords: Option<Vec<String>>,
    /// The movie's theatrical (cinema) release date.
    pub in_cinemas: Option<jiff::Timestamp>,
    /// The movie's physical media release date.
    pub physical_release: Option<jiff::Timestamp>,
    /// The movie's digital release date.
    pub digital_release: Option<jiff::Timestamp>,
    /// The movie's content certification/rating.
    pub certification: Option<String>,
    /// The movie's release year.
    pub year: Option<i32>,
    /// The movie's ratings from external sources.
    pub ratings: Option<models::Ratings>,
    /// The TMDB id of the collection this movie belongs to.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub collection_tmdb_id: Option<models::TmdbId>,
    /// The title of the collection this movie belongs to.
    pub collection_title: Option<String>,
    /// When Radarr last refreshed this metadata.
    pub last_info_sync: Option<jiff::Timestamp>,
    /// The movie's runtime, in minutes.
    pub runtime: Option<i32>,
    /// The movie's official website.
    pub website: Option<String>,
    /// The movie's IMDB id.
    pub imdb_id: Option<String>,
    /// The movie's title.
    pub title: Option<String>,
    /// The movie's title normalized for matching.
    pub clean_title: Option<String>,
    /// The title used for sort ordering.
    pub sort_title: Option<String>,
    /// The movie's release/availability status.
    pub status: Option<models::MovieStatusType>,
    /// The movie's plot overview.
    pub overview: Option<String>,
    /// Alternative titles known for this movie.
    pub alternative_titles: Option<Vec<models::AlternativeTitle>>,
    /// Translations of the movie's title and overview.
    pub translations: Option<Vec<models::MovieTranslation>>,
    /// A secondary release year, when the movie has one.
    pub secondary_year: Option<i32>,
    /// The `YouTube` video identifier of the movie's trailer.
    pub you_tube_trailer_id: Option<String>,
    /// The studio that produced the movie.
    pub studio: Option<String>,
    /// The movie's title in its original language.
    pub original_title: Option<String>,
    /// The original title normalized for matching.
    pub clean_original_title: Option<String>,
    /// The movie's original language.
    pub original_language: Option<models::Language>,
    /// TMDB ids of movies recommended alongside this one.
    pub recommendations: Option<Vec<i32>>,
    /// The movie's popularity score.
    pub popularity: Option<f64>,
    /// The movie was released recently. Computed by the server.
    pub is_recent_movie: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
