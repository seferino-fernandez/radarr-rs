//! The result of parsing a release title or file name.

use crate::models;
use serde::{Deserialize, Serialize};

/// The outcome of parsing a release title, including the movie it was
/// matched to, if any.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseResource {
    /// Radarr's database id for this parse result.
    pub id: Option<i32>,
    /// The release title that was parsed.
    pub title: Option<String>,
    /// The movie info extracted from the title.
    pub parsed_movie_info: Option<models::ParsedMovieInfo>,
    /// The library movie the release was matched to, if any.
    pub movie: Option<models::MovieResource>,
    /// The languages parsed from the release.
    pub languages: Option<Vec<models::Language>>,
    /// The custom formats matched against the release.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The total custom format score for the release.
    pub custom_format_score: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
