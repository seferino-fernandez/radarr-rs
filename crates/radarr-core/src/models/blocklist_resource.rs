//! A blocklisted release: a download Radarr will not grab again.

use crate::models;
use serde::{Deserialize, Serialize};

/// A single blocklist entry recording a release Radarr has rejected.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlocklistResource {
    /// Radarr's database id for this blocklist entry.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::BlocklistId>,
    /// The id of the movie this entry applies to.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub movie_id: Option<models::MovieId>,
    /// The release's original title as reported by the indexer.
    pub source_title: Option<String>,
    /// The languages detected in the release.
    pub languages: Option<Vec<models::Language>>,
    /// The quality of the blocklisted release.
    pub quality: Option<models::QualityModel>,
    /// The custom formats that matched this release.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// When the release was blocklisted.
    pub date: Option<jiff::Timestamp>,
    /// The download protocol used for the release.
    pub protocol: Option<models::DownloadProtocol>,
    /// The name of the indexer the release came from.
    pub indexer: Option<String>,
    /// The reason the release was blocklisted.
    pub message: Option<String>,
    /// The movie this blocklist entry belongs to.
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
