//! How strictly the server validates HTTPS certificates.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Controls certificate validation for outgoing HTTPS requests.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum CertificateValidationType {
        /// Validate certificates for all requests.
        Enabled = "enabled",
        /// Skip certificate validation for requests to local addresses.
        DisabledForLocalAddresses = "disabledForLocalAddresses",
        /// Skip certificate validation entirely.
        Disabled = "disabled",
    }
}
