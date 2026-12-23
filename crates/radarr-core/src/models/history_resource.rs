//! A single event in a movie's grab/import/failure history.

use crate::models;
use serde::{Deserialize, Serialize};

/// One history event recorded for a movie (grab, import, failure, etc.).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryResource {
    /// Radarr's database id for this history record.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::HistoryId>,
    /// The id of the movie this history event is for.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub movie_id: Option<models::MovieId>,
    /// The title of the release this event refers to.
    pub source_title: Option<String>,
    /// The languages of the release.
    pub languages: Option<Vec<models::Language>>,
    /// The quality of the release.
    pub quality: Option<models::QualityModel>,
    /// The custom formats matched against the release.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The total custom format score for the release.
    pub custom_format_score: Option<i32>,
    /// The release did not meet the movie's quality cutoff.
    pub quality_cutoff_not_met: Option<bool>,
    /// When this event occurred.
    pub date: Option<jiff::Timestamp>,
    /// The download client's id for the associated download.
    pub download_id: Option<String>,
    /// The kind of event this record represents.
    pub event_type: Option<models::MovieHistoryEventType>,
    /// Additional event-specific data.
    pub data: Option<std::collections::HashMap<String, serde_json::Value>>,
    /// The movie this history event belongs to.
    pub movie: Option<models::MovieResource>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
