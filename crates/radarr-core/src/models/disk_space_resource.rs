//! Free and total disk space for a mounted volume.

use crate::models;
use serde::{Deserialize, Serialize};

/// Disk space usage for one mount point Radarr can see.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskSpaceResource {
    /// Radarr's database id for this disk space entry.
    pub id: Option<i32>,
    /// The mount path.
    pub path: Option<String>,
    /// The volume's display label.
    pub label: Option<String>,
    /// The free space on the volume, in bytes.
    pub free_space: Option<i64>,
    /// The total capacity of the volume, in bytes.
    pub total_space: Option<i64>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
