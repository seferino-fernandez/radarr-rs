//! A filesystem entry visible on the Radarr host.

use crate::models;
use serde::{Deserialize, Serialize};

/// A filesystem entry visible on the Radarr host.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSystemModel {
    /// The entry kind.
    pub r#type: Option<models::FileSystemEntityType>,
    /// The entry name.
    pub name: Option<String>,
    /// The host path.
    pub path: Option<String>,
    /// The file extension.
    pub extension: Option<String>,
    /// The size in bytes.
    pub size: Option<i64>,
    /// The last modification date and time.
    pub last_modified: Option<jiff::Timestamp>,
    /// Unmodeled server fields preserved during serialization.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
