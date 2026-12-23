//! A media file on the Radarr host.

use crate::models;
use serde::{Deserialize, Serialize};

/// A media file on the Radarr host.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSystemMediaFileResource {
    /// The host path.
    pub path: Option<String>,
    /// The path relative to the requested directory.
    pub relative_path: Option<String>,
    /// The file name.
    pub name: Option<String>,
    /// Unmodeled server fields preserved during serialization.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
