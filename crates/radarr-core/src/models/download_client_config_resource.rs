//! Global settings controlling how Radarr handles completed downloads.

use crate::models;
use serde::{Deserialize, Serialize};

/// Download client handling settings shared across all download clients.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadClientConfigResource {
    /// Radarr's database id for this settings record.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ConfigId>,
    /// The folder name(s) download clients use for in-progress downloads.
    pub download_client_working_folders: Option<String>,
    /// Enable processing of completed downloads found in the download
    /// clients.
    pub enable_completed_download_handling: Option<bool>,
    /// How often, in minutes, Radarr checks for finished downloads.
    pub check_for_finished_download_interval: Option<i32>,
    /// Automatically search for a replacement when a download fails.
    pub auto_redownload_failed: Option<bool>,
    /// Automatically search for a replacement when a download grabbed via
    /// interactive search fails.
    pub auto_redownload_failed_from_interactive_search: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
