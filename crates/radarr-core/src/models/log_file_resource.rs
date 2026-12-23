//! A Radarr log file available for download.

use crate::models;
use serde::{Deserialize, Serialize};

/// A log file written by Radarr.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogFileResource {
    /// Radarr's database id for this log file.
    pub id: Option<i32>,
    /// The log file's name.
    pub filename: Option<String>,
    /// When the log file was last written to.
    pub last_write_time: Option<jiff::Timestamp>,
    /// The URL to fetch the log file's contents.
    pub contents_url: Option<String>,
    /// The URL to download the log file.
    pub download_url: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
