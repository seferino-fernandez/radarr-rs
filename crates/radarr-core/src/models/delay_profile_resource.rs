//! A delay profile: how long Radarr waits before grabbing a release.

use crate::models;
use serde::{Deserialize, Serialize};

/// A delay profile controlling how long Radarr waits on a release before
/// grabbing it, per protocol.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DelayProfileResource {
    /// Radarr's database id for this delay profile.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::DelayProfileId>,
    /// Usenet downloads are enabled for this profile.
    pub enable_usenet: Option<bool>,
    /// Torrent downloads are enabled for this profile.
    pub enable_torrent: Option<bool>,
    /// The protocol preferred when both usenet and torrent releases match
    /// equally.
    pub preferred_protocol: Option<models::DownloadProtocol>,
    /// The delay applied to usenet releases, in minutes.
    pub usenet_delay: Option<i32>,
    /// The delay applied to torrent releases, in minutes.
    pub torrent_delay: Option<i32>,
    /// Skip the delay if a release already meets the highest allowed
    /// quality.
    pub bypass_if_highest_quality: Option<bool>,
    /// Skip the delay if a release's custom format score is above the
    /// configured minimum.
    pub bypass_if_above_custom_format_score: Option<bool>,
    /// The custom format score threshold used by
    /// [`bypass_if_above_custom_format_score`](Self::bypass_if_above_custom_format_score).
    pub minimum_custom_format_score: Option<i32>,
    /// The profile's position relative to other delay profiles.
    pub order: Option<i32>,
    /// The ids of the tags this profile applies to.
    pub tags: Option<Vec<models::TagId>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
