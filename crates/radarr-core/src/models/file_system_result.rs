//! A directory listing on the Radarr host.

use crate::models;
use serde::{Deserialize, Serialize};

/// A directory listing on the Radarr host.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSystemResult {
    /// The parent path.
    pub parent: Option<String>,
    /// Directories in server order.
    pub directories: Option<Vec<models::FileSystemModel>>,
    /// Files in server order.
    pub files: Option<Vec<models::FileSystemModel>>,
    /// Unmodeled server fields preserved during serialization.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
