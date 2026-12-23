//! An alternative title stored on a movie's metadata record.

use crate::models;
use serde::{Deserialize, Serialize};

/// An alternative title (e.g. a regional or scene title) attached to a
/// [`models::MovieMetadata`] record.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlternativeTitle {
    /// Radarr's database id for this alternative title.
    pub id: Option<i32>,
    /// Where this alternative title came from.
    pub source_type: Option<models::SourceType>,
    /// The id of the movie metadata this title belongs to.
    pub movie_metadata_id: Option<i32>,
    /// The alternative title text.
    pub title: Option<String>,
    /// A normalized form of the title used for matching.
    pub clean_title: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
