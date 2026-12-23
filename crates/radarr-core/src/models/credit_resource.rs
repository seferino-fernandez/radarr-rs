//! A cast or crew credit for a movie.

use crate::models;
use serde::{Deserialize, Serialize};

/// A single cast or crew member credited on a movie.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditResource {
    /// Radarr's database id for this credit.
    pub id: Option<i32>,
    /// The credited person's name.
    pub person_name: Option<String>,
    /// TMDB's id for this specific credit.
    pub credit_tmdb_id: Option<String>,
    /// The credited person's TMDB id.
    pub person_tmdb_id: Option<i32>,
    /// The id of the movie metadata this credit belongs to.
    pub movie_metadata_id: Option<i32>,
    /// Images (e.g. headshots) for the credited person.
    pub images: Option<Vec<models::MediaCover>>,
    /// The crew department the person worked in.
    pub department: Option<String>,
    /// The crew job title.
    pub job: Option<String>,
    /// The character played, for cast credits.
    pub character: Option<String>,
    /// The display order of this credit relative to others.
    pub order: Option<i32>,
    /// Whether this is a cast or crew credit.
    pub r#type: Option<models::CreditType>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
