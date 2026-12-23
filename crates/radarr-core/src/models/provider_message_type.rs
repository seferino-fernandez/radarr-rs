//! The severity of a provider message.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The severity of a [`ProviderMessage`](crate::models::ProviderMessage).
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ProviderMessageType {
        /// An informational message.
        Info = "info",
        /// A warning message.
        Warning = "warning",
        /// An error message.
        Error = "error",
    }
}
