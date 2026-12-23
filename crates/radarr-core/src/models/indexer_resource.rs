//! A configured indexer Radarr searches for releases.

use crate::models;
use serde::{Deserialize, Serialize};

/// An indexer and the settings Radarr uses when searching it for releases.
///
/// `Debug` masks credentials by the same rules as [`crate::Redacted`].
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexerResource {
    /// Radarr's database id for this indexer.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::IndexerId>,
    /// The indexer's display name.
    pub name: Option<String>,
    /// The implementation-specific settings fields.
    pub fields: Option<Vec<models::Field>>,
    /// The human-readable name of the indexer implementation.
    pub implementation_name: Option<String>,
    /// The indexer implementation's internal name.
    pub implementation: Option<String>,
    /// The name of the settings contract used to validate [`fields`](Self::fields).
    pub config_contract: Option<String>,
    /// A link to more information about this indexer.
    pub info_link: Option<String>,
    /// A status or configuration message from the indexer.
    pub message: Option<models::ProviderMessage>,
    /// The ids of tags applied to this indexer.
    pub tags: Option<Vec<models::TagId>>,
    /// Preset configurations offered for this indexer implementation.
    pub presets: Option<Vec<IndexerResource>>,
    /// RSS sync is enabled for this indexer.
    pub enable_rss: Option<bool>,
    /// Automatic search is enabled for this indexer.
    pub enable_automatic_search: Option<bool>,
    /// Interactive search is enabled for this indexer.
    pub enable_interactive_search: Option<bool>,
    /// The indexer implementation supports RSS sync.
    pub supports_rss: Option<bool>,
    /// The indexer implementation supports search.
    pub supports_search: Option<bool>,
    /// The download protocol this indexer's releases use.
    pub protocol: Option<models::DownloadProtocol>,
    /// The indexer's priority relative to other indexers.
    pub priority: Option<i32>,
    /// The id of the download client releases from this indexer are sent
    /// to.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub download_client_id: Option<models::DownloadClientId>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}

impl std::fmt::Debug for IndexerResource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted("IndexerResource", self, formatter)
    }
}
