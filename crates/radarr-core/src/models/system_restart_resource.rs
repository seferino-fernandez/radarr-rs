//! The response to `POST /api/v3/system/restart`.

use crate::models;
use serde::{Deserialize, Serialize};

/// Radarr's answer to a restart request.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemRestartResource {
    /// Whether Radarr accepted the request and is restarting. Radarr
    /// schedules the restart and answers before it begins.
    pub restarting: Option<bool>,
    /// Server fields this model doesn't type, kept rather than dropped.
    /// Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
