//! The kind of a path on the Radarr host.

use crate::models;
use serde::{Deserialize, Serialize};

/// The kind of a path on the Radarr host.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSystemTypeResource {
    /// The path kind.
    pub r#type: Option<models::FileSystemEntityType>,
    /// Unmodeled server fields preserved during serialization.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
