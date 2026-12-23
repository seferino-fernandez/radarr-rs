//! A configured notification connection.

use crate::models;
use serde::{Deserialize, Serialize};

/// A notification provider instance, its dynamic settings, and which
/// events it is triggered on.
///
/// `Debug` masks credentials by the same rules as [`crate::Redacted`].
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationResource {
    /// Radarr's database id for this notification.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::NotificationId>,
    /// The user-assigned name for this notification.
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
    /// The ids of tags applied to this notification.
    pub tags: Option<Vec<models::TagId>>,
    /// Preset configurations offered for this provider implementation.
    pub presets: Option<Vec<NotificationResource>>,
    /// A link associated with this notification.
    pub link: Option<String>,
    /// Trigger this notification when a release is grabbed.
    pub on_grab: Option<bool>,
    /// Trigger this notification when a movie is downloaded and imported.
    pub on_download: Option<bool>,
    /// Trigger this notification when an existing movie file is upgraded.
    pub on_upgrade: Option<bool>,
    /// Trigger this notification when a movie file is renamed.
    pub on_rename: Option<bool>,
    /// Trigger this notification when a movie is added to the library.
    pub on_movie_added: Option<bool>,
    /// Trigger this notification when a movie is deleted.
    pub on_movie_delete: Option<bool>,
    /// Trigger this notification when a movie file is deleted.
    pub on_movie_file_delete: Option<bool>,
    /// Trigger this notification when a movie file is deleted for an
    /// upgrade.
    pub on_movie_file_delete_for_upgrade: Option<bool>,
    /// Trigger this notification when a health check issue is detected.
    pub on_health_issue: Option<bool>,
    /// Include health warnings, not just errors, in health notifications.
    pub include_health_warnings: Option<bool>,
    /// Trigger this notification when a health check issue is resolved.
    pub on_health_restored: Option<bool>,
    /// Trigger this notification when Radarr itself is updated.
    pub on_application_update: Option<bool>,
    /// Trigger this notification when a manual interaction is required.
    pub on_manual_interaction_required: Option<bool>,
    /// The provider implementation supports the on-grab event.
    pub supports_on_grab: Option<bool>,
    /// The provider implementation supports the on-download event.
    pub supports_on_download: Option<bool>,
    /// The provider implementation supports the on-upgrade event.
    pub supports_on_upgrade: Option<bool>,
    /// The provider implementation supports the on-rename event.
    pub supports_on_rename: Option<bool>,
    /// The provider implementation supports the on-movie-added event.
    pub supports_on_movie_added: Option<bool>,
    /// The provider implementation supports the on-movie-delete event.
    pub supports_on_movie_delete: Option<bool>,
    /// The provider implementation supports the on-movie-file-delete
    /// event.
    pub supports_on_movie_file_delete: Option<bool>,
    /// The provider implementation supports the on-movie-file-delete-for-
    /// upgrade event.
    pub supports_on_movie_file_delete_for_upgrade: Option<bool>,
    /// The provider implementation supports the on-health-issue event.
    pub supports_on_health_issue: Option<bool>,
    /// The provider implementation supports the on-health-restored event.
    pub supports_on_health_restored: Option<bool>,
    /// The provider implementation supports the on-application-update
    /// event.
    pub supports_on_application_update: Option<bool>,
    /// The provider implementation supports the on-manual-interaction-
    /// required event.
    pub supports_on_manual_interaction_required: Option<bool>,
    /// The command Radarr runs to test this notification.
    pub test_command: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}

impl std::fmt::Debug for NotificationResource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted("NotificationResource", self, formatter)
    }
}
