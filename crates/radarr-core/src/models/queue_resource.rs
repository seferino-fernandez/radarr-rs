//! A single item in the movie download queue.

use crate::models;
use serde::{Deserialize, Serialize};

/// A release currently downloading, importing, or blocked in the queue.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueResource {
    /// Radarr's database id for this queue item.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::QueueItemId>,
    /// The id of the movie this download is for.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub movie_id: Option<models::MovieId>,
    /// The movie this download is for.
    pub movie: Option<models::MovieResource>,
    /// Languages detected for this release.
    pub languages: Option<Vec<models::Language>>,
    /// The quality of this release.
    pub quality: Option<models::QualityModel>,
    /// Custom formats matched by this release.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The total custom format score for this release.
    pub custom_format_score: Option<i32>,
    /// Total size of the download, in bytes.
    pub size: Option<f64>,
    /// The release title.
    pub title: Option<String>,
    /// Estimated time the download will finish.
    pub estimated_completion_time: Option<jiff::Timestamp>,
    /// When this item was added to the queue.
    pub added: Option<jiff::Timestamp>,
    /// The current queue status of this item.
    pub status: Option<models::QueueStatus>,
    /// The severity of any tracked download issue.
    pub tracked_download_status: Option<models::TrackedDownloadStatus>,
    /// The current stage of the tracked download's lifecycle.
    pub tracked_download_state: Option<models::TrackedDownloadState>,
    /// Human-readable status and warning messages for this item.
    pub status_messages: Option<Vec<models::TrackedDownloadStatusMessage>>,
    /// The error message, if this item failed.
    pub error_message: Option<String>,
    /// The download client's own id for this download.
    pub download_id: Option<String>,
    /// The download protocol used (usenet or torrent).
    pub protocol: Option<models::DownloadProtocol>,
    /// The name of the download client handling this item.
    pub download_client: Option<String>,
    /// Whether the download client has a post-import category configured.
    pub download_client_has_post_import_category: Option<bool>,
    /// The name of the indexer that supplied this release.
    pub indexer: Option<String>,
    /// The path the completed download will be output to.
    pub output_path: Option<String>,
    /// Bytes remaining to download.
    pub sizeleft: Option<f64>,
    /// Time remaining until the download completes, as a duration string.
    pub timeleft: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
