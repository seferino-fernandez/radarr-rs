//! A release found by searching indexers.

use crate::models;
use serde::{Deserialize, Serialize};

/// A candidate release returned by an indexer search, before it is grabbed.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseResource {
    /// Radarr's database id for this release, when it originates from the
    /// download history rather than a live search.
    pub id: Option<i32>,
    /// The indexer's unique identifier for this release.
    pub guid: Option<String>,
    /// The release's parsed quality.
    pub quality: Option<models::QualityModel>,
    /// Custom formats matched by this release.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The total custom format score for this release.
    pub custom_format_score: Option<i32>,
    /// When this release was last grabbed and when it last failed, from
    /// the movie's download history.
    pub history: Option<models::ReleaseHistoryResource>,
    /// The weight used to rank this release's quality against others.
    pub quality_weight: Option<i32>,
    /// The release's age, in days.
    pub age: Option<i32>,
    /// The release's age, in hours.
    pub age_hours: Option<f64>,
    /// The release's age, in minutes.
    pub age_minutes: Option<f64>,
    /// The release size, in bytes.
    pub size: Option<i64>,
    /// The id of the indexer that supplied this release.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub indexer_id: Option<models::IndexerId>,
    /// The name of the indexer that supplied this release.
    pub indexer: Option<String>,
    /// The release group's name, parsed from the release title.
    pub release_group: Option<String>,
    /// A secondary release group tag, parsed from the release title.
    pub sub_group: Option<String>,
    /// A hash identifying the release, when the indexer provides one.
    pub release_hash: Option<String>,
    /// The release's raw title.
    pub title: Option<String>,
    /// Whether this release comes from a scene group source.
    pub scene_source: Option<bool>,
    /// The movie titles this release was matched against.
    pub movie_titles: Option<Vec<String>>,
    /// Languages detected for this release.
    pub languages: Option<Vec<models::Language>>,
    /// The id of the movie this release was matched to, if any.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub mapped_movie_id: Option<models::MovieId>,
    /// Whether this release passed all quality profile and release profile
    /// checks.
    pub approved: Option<bool>,
    /// Whether this release was rejected for a reason that might not apply
    /// on a later attempt.
    pub temporarily_rejected: Option<bool>,
    /// Whether this release was rejected.
    pub rejected: Option<bool>,
    /// The TMDB id this release was matched to.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub tmdb_id: Option<models::TmdbId>,
    /// The `IMDb` identifier (numeric part) this release was matched to.
    pub imdb_id: Option<i32>,
    /// The reasons this release was rejected, if any.
    pub rejections: Option<Vec<String>>,
    /// When the indexer published this release.
    pub publish_date: Option<jiff::Timestamp>,
    /// A URL to the release's comments or discussion page.
    pub comment_url: Option<String>,
    /// The URL used to fetch the release (torrent/NZB file).
    pub download_url: Option<String>,
    /// A URL to the release's info page on the indexer.
    pub info_url: Option<String>,
    /// Whether this release matches a movie the user explicitly requested.
    pub movie_requested: Option<bool>,
    /// Whether Radarr is allowed to grab this release.
    pub download_allowed: Option<bool>,
    /// The weight used to rank this release overall against other
    /// candidates.
    pub release_weight: Option<i32>,
    /// The edition parsed from the release title (e.g. director's cut).
    pub edition: Option<String>,
    /// The magnet URI, for torrent releases.
    pub magnet_url: Option<String>,
    /// The torrent info hash, for torrent releases.
    pub info_hash: Option<String>,
    /// The number of torrent seeders, when known.
    pub seeders: Option<i32>,
    /// The number of torrent leechers, when known.
    pub leechers: Option<i32>,
    /// The download protocol this release uses (usenet or torrent).
    pub protocol: Option<models::DownloadProtocol>,
    /// Indexer-specific flags for this release (e.g. freeleech).
    pub indexer_flags: Option<serde_json::Value>,
    /// The id of the movie this release is grabbed for, once known.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub movie_id: Option<models::MovieId>,
    /// The id of the download client this release was sent to, once grabbed.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub download_client_id: Option<models::DownloadClientId>,
    /// The name of the download client this release was sent to, once grabbed.
    pub download_client: Option<String>,
    /// Whether grabbing this release should override normal quality profile
    /// decisions.
    pub should_override: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
