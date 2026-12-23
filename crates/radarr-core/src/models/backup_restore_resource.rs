//! The response to a backup restore, by id or by uploaded archive.

use crate::models;
use serde::{Deserialize, Serialize};

/// Radarr's answer to `POST /api/v3/system/backup/restore/{id}` and
/// `POST /api/v3/system/backup/restore/upload`.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRestoreResource {
    /// Whether Radarr must be restarted to load the restored backup. A
    /// restore never restarts Radarr itself.
    pub restart_required: Option<bool>,
    /// Server fields this model doesn't type, kept rather than dropped.
    /// Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
