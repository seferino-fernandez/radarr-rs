//! Global settings controlling how indexers are used.

use crate::models;
use serde::{Deserialize, Serialize};

/// Indexer settings shared across all indexers.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexerConfigResource {
    /// Radarr's database id for this settings record.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ConfigId>,
    /// Ignore results newer than this many minutes.
    pub minimum_age: Option<i32>,
    /// Ignore results larger than this size, in megabytes.
    pub maximum_size: Option<i32>,
    /// Usenet retention, in days: ignore usenet results older than this. `0`
    /// means unlimited.
    pub retention: Option<i32>,
    /// How often, in minutes, RSS feeds are synced.
    pub rss_sync_interval: Option<i32>,
    /// Prefer releases with indexer flags set (e.g. freeleech).
    pub prefer_indexer_flags: Option<bool>,
    /// How many days after a movie's availability date to wait before
    /// searching indexers for it.
    pub availability_delay: Option<i32>,
    /// Allow releases with hardcoded subtitles.
    pub allow_hardcoded_subs: Option<bool>,
    /// The release terms allowed even when hardcoded subtitles are otherwise
    /// disallowed.
    pub whitelisted_hardcoded_subs: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
