//! Server host, authentication, logging, update, proxy, and backup
//! settings.

use std::fmt;

use crate::models;
use serde::{Deserialize, Serialize};

/// The instance-wide host configuration Radarr runs with.
///
/// `Debug` hides the API key, the passwords and the OIDC client secret, so
/// logging the settings never prints them.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostConfigResource {
    /// Radarr's database id for this settings record.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ConfigId>,
    /// The address the server binds to.
    pub bind_address: Option<String>,
    /// The port the server listens on for HTTP.
    pub port: Option<i32>,
    /// The port the server listens on for HTTPS.
    pub ssl_port: Option<i32>,
    /// Enable HTTPS.
    pub enable_ssl: Option<bool>,
    /// Open a browser window when the server starts.
    pub launch_browser: Option<bool>,
    /// Which authentication scheme protects the UI and API.
    pub authentication_method: Option<models::AuthenticationType>,
    /// Whether authentication is enforced for requests from local
    /// addresses.
    pub authentication_required: Option<models::AuthenticationRequiredType>,
    /// Send anonymous usage analytics.
    pub analytics_enabled: Option<bool>,
    /// The username for authentication.
    pub username: Option<String>,
    /// The password for authentication.
    pub password: Option<String>,
    /// The password confirmation entered when setting the password.
    pub password_confirmation: Option<String>,
    /// The minimum log level written to the log file.
    pub log_level: Option<String>,
    /// The maximum size, in megabytes, of the log file before it is rotated.
    pub log_size_limit: Option<i32>,
    /// The minimum log level written to the console.
    pub console_log_level: Option<String>,
    /// The update branch to track.
    pub branch: Option<String>,
    /// The API key used to authenticate API requests.
    pub api_key: Option<String>,
    /// The path to the SSL certificate file.
    pub ssl_cert_path: Option<String>,
    /// The path to the SSL private key file, used with a PEM certificate.
    pub ssl_key_path: Option<String>,
    /// The password protecting the SSL certificate file.
    pub ssl_cert_password: Option<String>,
    /// The base URL path the server is served under (for reverse proxies).
    pub url_base: Option<String>,
    /// The instance name shown in the UI and browser title.
    pub instance_name: Option<String>,
    /// The externally reachable URL for this instance.
    pub application_url: Option<String>,
    /// Install updates automatically when they are found.
    pub update_automatically: Option<bool>,
    /// How Radarr installs updates.
    pub update_mechanism: Option<models::UpdateMechanism>,
    /// The path to a custom update script, when [`update_mechanism`](Self::update_mechanism) is
    /// script-based.
    pub update_script_path: Option<String>,
    /// Use a proxy for outgoing HTTP requests.
    pub proxy_enabled: Option<bool>,
    /// The proxy protocol to use.
    pub proxy_type: Option<models::ProxyType>,
    /// The proxy server's hostname.
    pub proxy_hostname: Option<String>,
    /// The proxy server's port.
    pub proxy_port: Option<i32>,
    /// The username for proxy authentication.
    pub proxy_username: Option<String>,
    /// The password for proxy authentication.
    pub proxy_password: Option<String>,
    /// Addresses that bypass the proxy.
    pub proxy_bypass_filter: Option<String>,
    /// Bypass the proxy for local addresses.
    pub proxy_bypass_local_addresses: Option<bool>,
    /// How strictly HTTPS certificates are validated for outgoing
    /// requests.
    pub certificate_validation: Option<models::CertificateValidationType>,
    /// The folder backups are written to.
    pub backup_folder: Option<String>,
    /// How often, in days, automatic backups run.
    pub backup_interval: Option<i32>,
    /// How many days automatic backups are kept.
    pub backup_retention: Option<i32>,
    /// Treat CGNAT address ranges as local addresses.
    pub trust_cgnat_ip_addresses: Option<bool>,
    /// The comma-separated host names the server accepts requests for (hostname
    /// validation). Radarr rejects a write that omits it.
    pub allowed_hosts: Option<String>,
    /// The comma-separated networks Radarr treats as trusted. Omitting it from
    /// a write clears the saved value.
    pub trusted_networks: Option<String>,
    /// The OIDC provider (authority) URL used for OIDC authentication.
    pub oidc_authority: Option<String>,
    /// The client id registered with the OIDC provider.
    pub oidc_client_id: Option<String>,
    /// The client secret registered with the OIDC provider.
    pub oidc_client_secret: Option<String>,
    /// The scopes requested from the OIDC provider.
    pub oidc_scopes: Option<String>,
    /// The OIDC claim used to identify the signed-in user.
    pub oidc_user_identifier: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}

impl fmt::Debug for HostConfigResource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = self.clone();
        for secret in [
            &mut shown.password,
            &mut shown.password_confirmation,
            &mut shown.api_key,
            &mut shown.ssl_cert_password,
            &mut shown.proxy_password,
            &mut shown.oidc_client_secret,
        ]
        .into_iter()
        .flatten()
        {
            "[REDACTED]".clone_into(secret);
        }
        // Unknown values can be secrets too; their own `Debug` prints names only.
        let extra = std::mem::take(&mut shown.extra);
        let settings = serde_json::to_value(shown).map_err(|_unserializable| fmt::Error)?;
        f.debug_tuple("HostConfigResource")
            .field(&settings)
            .field(&extra)
            .finish()
    }
}
