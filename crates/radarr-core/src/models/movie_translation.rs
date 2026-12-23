//! A translated title and overview stored on a movie's metadata record.

use crate::models;
use serde::{Deserialize, Serialize};

/// A translation of a movie's title and overview into one language,
/// attached to a [`models::MovieMetadata`] record.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieTranslation {
    /// Radarr's database id for this translation.
    pub id: Option<i32>,
    /// The id of the movie metadata this translation belongs to.
    pub movie_metadata_id: Option<i32>,
    /// The translated title.
    pub title: Option<String>,
    /// A normalized form of the translated title used for matching.
    pub clean_title: Option<String>,
    /// The translated plot overview.
    pub overview: Option<String>,
    /// The language of this translation.
    pub language: Option<models::Language>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
