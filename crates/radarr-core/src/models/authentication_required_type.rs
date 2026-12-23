//! Whether authentication is required for local network requests.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Controls whether authentication is enforced for requests from local
    /// addresses.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum AuthenticationRequiredType {
        /// Authentication is required for all requests.
        Enabled = "enabled",
        /// Authentication is not required for requests from local addresses.
        DisabledForLocalAddresses = "disabledForLocalAddresses",
        /// Authentication is not required for requests from localhost.
        DisabledForLocalhost = "disabledForLocalhost",
    }
}
