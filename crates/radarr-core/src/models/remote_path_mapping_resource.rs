//! A path mapping between a remote download client and Radarr's file system.

use crate::models;
use serde::{Deserialize, Serialize};

/// Maps a remote download client's file paths to local paths Radarr can read.
///
/// Needed when the download client and Radarr see the same files under
/// different mount points.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemotePathMappingResource {
    /// Radarr's database id for this mapping.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::RemotePathMappingId>,
    /// The download client's host name or address this mapping applies to.
    pub host: Option<String>,
    /// The path as seen by the remote download client.
    pub remote_path: Option<String>,
    /// The corresponding path as seen locally by Radarr.
    pub local_path: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
