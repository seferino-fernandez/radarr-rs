//! The authentication method the server uses.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Which authentication scheme protects the server's UI and API.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum AuthenticationType {
        /// No authentication is required.
        None = "none",
        /// HTTP basic authentication.
        Basic = "basic",
        /// Form-based login authentication.
        Forms = "forms",
        /// Authentication is delegated to an external provider.
        External = "external",
        /// `OpenID` Connect single sign-on.
        Oidc = "oidc",
    }
}
