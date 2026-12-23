//! Radarr's own runtime and build information.

use crate::models;
use serde::{Deserialize, Serialize};

/// A snapshot of the running Radarr instance: version, platform, database,
/// and update mechanism.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemResource {
    /// The application's display name.
    pub app_name: Option<String>,
    /// The user-configured name for this instance.
    pub instance_name: Option<String>,
    /// Radarr's version string.
    pub version: Option<String>,
    /// When this build of Radarr was compiled.
    pub build_time: Option<jiff::Timestamp>,
    /// Whether this build was compiled in debug mode.
    pub is_debug: Option<bool>,
    /// Whether this build was compiled in production mode.
    pub is_production: Option<bool>,
    /// Whether the current process is running with administrator
    /// privileges.
    pub is_admin: Option<bool>,
    /// Whether the process is attached to an interactive user session.
    pub is_user_interactive: Option<bool>,
    /// The directory the application was started from.
    pub startup_path: Option<String>,
    /// The directory Radarr stores its application data in.
    pub app_data: Option<String>,
    /// The host operating system's name.
    pub os_name: Option<String>,
    /// The host operating system's version.
    pub os_version: Option<String>,
    /// Whether this build runs on .NET Core.
    pub is_net_core: Option<bool>,
    /// Whether the host operating system is Linux.
    pub is_linux: Option<bool>,
    /// Whether the host operating system is macOS.
    pub is_osx: Option<bool>,
    /// Whether the host operating system is Windows.
    pub is_windows: Option<bool>,
    /// Whether Radarr is running inside a Docker container.
    pub is_docker: Option<bool>,
    /// Whether Radarr detected that it is running inside a container.
    pub is_containerized: Option<bool>,
    /// The runtime mode Radarr is operating in (console, service, tray).
    pub mode: Option<models::RuntimeMode>,
    /// The update branch this instance tracks.
    pub branch: Option<String>,
    /// The database engine backing this instance.
    pub database_type: Option<models::DatabaseType>,
    /// The database engine's version string.
    pub database_version: Option<String>,
    /// The authentication method configured for the web UI and API.
    pub authentication: Option<models::AuthenticationType>,
    /// The database schema's current migration version.
    pub migration_version: Option<i32>,
    /// The URL base path Radarr is served under.
    pub url_base: Option<String>,
    /// The .NET runtime version in use.
    pub runtime_version: Option<String>,
    /// The .NET runtime's name.
    pub runtime_name: Option<String>,
    /// When the current process started.
    pub start_time: Option<jiff::Timestamp>,
    /// The installed package's version string.
    pub package_version: Option<String>,
    /// The installed package's author.
    pub package_author: Option<String>,
    /// How this installation receives updates.
    pub package_update_mechanism: Option<models::UpdateMechanism>,
    /// A human-readable note about the update mechanism (e.g. why updates are
    /// disabled).
    pub package_update_mechanism_message: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
