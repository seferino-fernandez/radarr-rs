//! A single rating source's score for a movie.

use crate::models;
use serde::{Deserialize, Serialize};

/// Stores one external source's rating for a movie.
///
/// Sources include `IMDb` and `TMDB`.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RatingChild {
    /// The number of votes behind this rating.
    pub votes: Option<i32>,
    /// The rating value.
    pub value: Option<f64>,
    /// Whether this is a user or critic rating.
    pub r#type: Option<models::RatingType>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
