//! A folder under a root folder that is not mapped to any movie.

use crate::models;
use serde::{Deserialize, Serialize};

/// A subfolder of a root folder that Radarr found on disk but has not
/// associated with any movie in the library.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnmappedFolder {
    /// The folder's name.
    pub name: Option<String>,
    /// The folder's full file system path.
    pub path: Option<String>,
    /// The folder's path relative to its root folder.
    pub relative_path: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
