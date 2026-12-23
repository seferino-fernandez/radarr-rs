//! The response to `POST /api/v3/system/shutdown`.

use crate::models;
use serde::{Deserialize, Serialize};

/// Radarr's answer to a shutdown request.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemShutdownResource {
    /// Whether Radarr accepted the request and is shutting down. Radarr
    /// schedules the shutdown and answers before it begins.
    pub shutting_down: Option<bool>,
    /// Server fields this model doesn't type, kept rather than dropped.
    /// Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
