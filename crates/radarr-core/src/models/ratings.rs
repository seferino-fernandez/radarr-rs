//! A movie's ratings across external sources.

use crate::models;
use serde::{Deserialize, Serialize};

/// A movie's ratings from each external source Radarr tracks.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ratings {
    /// The rating reported by `IMDb`.
    pub imdb: Option<models::RatingChild>,
    /// The TMDB rating.
    pub tmdb: Option<models::RatingChild>,
    /// The Metacritic rating.
    pub metacritic: Option<models::RatingChild>,
    /// The Rotten Tomatoes rating.
    pub rotten_tomatoes: Option<models::RatingChild>,
    /// The Trakt rating.
    pub trakt: Option<models::RatingChild>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
