//! Bulk-edit envelope for applying the same settings to several download
//! clients at once.

use crate::models;
use serde::{Deserialize, Serialize};

/// A bulk edit applied to the download clients identified by [`ids`](Self::ids).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadClientBulkResource {
    /// The ids of the download clients to edit.
    pub ids: Option<Vec<models::DownloadClientId>>,
    /// The tag ids to apply, per [`apply_tags`](Self::apply_tags).
    pub tags: Option<Vec<models::TagId>>,
    /// How to combine [`tags`](Self::tags) with each download client's existing tags.
    pub apply_tags: Option<models::ApplyTags>,
    /// Enable or disable the download clients.
    pub enable: Option<bool>,
    /// The download client priority to set.
    pub priority: Option<i32>,
    /// Whether to remove completed downloads from the client.
    pub remove_completed_downloads: Option<bool>,
    /// Whether to remove failed downloads from the client.
    pub remove_failed_downloads: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
