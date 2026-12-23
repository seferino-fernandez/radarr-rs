//! A configured root folder movies can be stored under.

use crate::models;
use serde::{Deserialize, Serialize};

/// A base directory Radarr can place movies in, along with its
/// accessibility and free disk space.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootFolderResource {
    /// Radarr's database id for this root folder.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::RootFolderId>,
    /// The folder's file system path.
    pub path: Option<String>,
    /// Whether Radarr can currently access this folder.
    pub accessible: Option<bool>,
    /// Free disk space available under this folder, in bytes.
    pub free_space: Option<i64>,
    /// Subfolders under this root that are not mapped to any movie.
    pub unmapped_folders: Option<Vec<models::UnmappedFolder>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
