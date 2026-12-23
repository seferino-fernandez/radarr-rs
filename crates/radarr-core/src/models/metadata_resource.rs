//! A configured metadata consumer (e.g. Kodi, Emby, Roksbox).

use crate::models;
use serde::{Deserialize, Serialize};

/// A metadata provider instance and its dynamic settings.
///
/// `Debug` masks credentials by the same rules as [`crate::Redacted`].
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataResource {
    /// Radarr's database id for this metadata provider.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::MetadataId>,
    /// The user-assigned name for this metadata provider.
    pub name: Option<String>,
    /// The provider's dynamic settings fields.
    pub fields: Option<Vec<models::Field>>,
    /// The display name of the provider implementation.
    pub implementation_name: Option<String>,
    /// The internal name of the provider implementation.
    pub implementation: Option<String>,
    /// The name of the settings schema (config contract) this provider uses.
    pub config_contract: Option<String>,
    /// A link to more information about this provider.
    pub info_link: Option<String>,
    /// A status or configuration message from the provider.
    pub message: Option<models::ProviderMessage>,
    /// The ids of tags applied to this provider.
    pub tags: Option<Vec<models::TagId>>,
    /// Preset configurations offered for this provider implementation.
    pub presets: Option<Vec<MetadataResource>>,
    /// This metadata provider is enabled.
    pub enable: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}

impl std::fmt::Debug for MetadataResource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted("MetadataResource", self, formatter)
    }
}
