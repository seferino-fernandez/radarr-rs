//! A configured import list Radarr syncs movies from.

use crate::models;
use serde::{Deserialize, Serialize};

/// An import list and the settings Radarr uses when syncing movies from it.
///
/// `Debug` masks credentials by the same rules as [`crate::Redacted`].
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportListResource {
    /// Radarr's database id for this import list.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ImportListId>,
    /// The import list's display name.
    pub name: Option<String>,
    /// The implementation-specific settings fields.
    pub fields: Option<Vec<models::Field>>,
    /// The human-readable name of the import list implementation.
    pub implementation_name: Option<String>,
    /// The import list implementation's internal name.
    pub implementation: Option<String>,
    /// The name of the settings contract used to validate [`fields`](Self::fields).
    pub config_contract: Option<String>,
    /// A link to more information about this import list.
    pub info_link: Option<String>,
    /// A status or configuration message from the import list.
    pub message: Option<models::ProviderMessage>,
    /// The ids of tags applied to this import list.
    pub tags: Option<Vec<models::TagId>>,
    /// Preset configurations offered for this import list implementation.
    pub presets: Option<Vec<ImportListResource>>,
    /// The import list is enabled.
    pub enabled: Option<bool>,
    /// Automatically add movies found on this list to the library.
    pub enable_auto: Option<bool>,
    /// Which movies to monitor when added from this list.
    pub monitor: Option<models::MonitorTypes>,
    /// The root folder used for movies added from this list.
    pub root_folder_path: Option<String>,
    /// The id of the quality profile used for movies added from this
    /// list.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub quality_profile_id: Option<models::QualityProfileId>,
    /// Trigger a search when a movie from this list is added.
    pub search_on_add: Option<bool>,
    /// The minimum availability required before movies from this list are
    /// added.
    pub minimum_availability: Option<models::MovieStatusType>,
    /// The category of import list this is (e.g. TMDB, Trakt, Plex).
    pub list_type: Option<models::ImportListType>,
    /// The order this list is processed in relative to other import
    /// lists.
    pub list_order: Option<i32>,
    /// The minimum interval, formatted as a duration string, between
    /// automatic refreshes of this list.
    pub min_refresh_interval: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}

impl std::fmt::Debug for ImportListResource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted("ImportListResource", self, formatter)
    }
}
