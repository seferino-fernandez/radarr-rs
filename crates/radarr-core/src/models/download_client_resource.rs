//! A configured download client (e.g. a Usenet or torrent client) that
//! Radarr sends releases to.

use crate::models;
use serde::{Deserialize, Serialize};

/// A download client and the settings Radarr uses to send releases to it.
///
/// `Debug` masks credentials by the same rules as [`crate::Redacted`].
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadClientResource {
    /// Radarr's database id for this download client.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::DownloadClientId>,
    /// The download client's display name.
    pub name: Option<String>,
    /// The implementation-specific settings fields.
    pub fields: Option<Vec<models::Field>>,
    /// The human-readable name of the download client implementation.
    pub implementation_name: Option<String>,
    /// The download client implementation's internal name.
    pub implementation: Option<String>,
    /// The name of the settings contract used to validate [`fields`](Self::fields).
    pub config_contract: Option<String>,
    /// A link to more information about this download client.
    pub info_link: Option<String>,
    /// A status or configuration message from the download client.
    pub message: Option<models::ProviderMessage>,
    /// The ids of tags applied to this download client.
    pub tags: Option<Vec<models::TagId>>,
    /// Preset configurations offered for this download client implementation.
    pub presets: Option<Vec<DownloadClientResource>>,
    /// The download client is enabled.
    pub enable: Option<bool>,
    /// The download protocol this client handles.
    pub protocol: Option<models::DownloadProtocol>,
    /// The download client's priority relative to other clients of the
    /// same protocol.
    pub priority: Option<i32>,
    /// Remove completed downloads from this client after import.
    pub remove_completed_downloads: Option<bool>,
    /// Remove failed downloads from this client.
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

impl std::fmt::Debug for DownloadClientResource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted("DownloadClientResource", self, formatter)
    }
}
