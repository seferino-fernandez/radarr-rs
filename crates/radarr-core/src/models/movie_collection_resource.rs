//! A lightweight reference to the TMDB collection a movie belongs to.

use crate::models;
use serde::{Deserialize, Serialize};

/// The TMDB collection a [`MovieResource`](crate::models::MovieResource)
/// belongs to, embedded in the movie's
/// [`collection`](crate::models::MovieResource::collection) field.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieCollectionResource {
    /// The collection's title.
    pub title: Option<String>,
    /// The collection's TMDB id.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub tmdb_id: Option<models::TmdbId>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
