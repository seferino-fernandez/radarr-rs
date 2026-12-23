//! A backup archive of the server's database and configuration.

use crate::models;
use serde::{Deserialize, Serialize};

/// A single backup file known to the server.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResource {
    /// Radarr's database id for this backup.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::BackupId>,
    /// The backup file's name.
    pub name: Option<String>,
    /// The path to the backup file on disk.
    pub path: Option<String>,
    /// How the backup was created.
    pub r#type: Option<models::BackupType>,
    /// The size of the backup file in bytes.
    pub size: Option<i64>,
    /// When the backup was taken.
    pub time: Option<jiff::Timestamp>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
