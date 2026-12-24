//! How sensitive a settings field's value is.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The sensitivity level of a provider settings field, used to decide how
    /// Radarr masks its value in the UI and logs.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum PrivacyLevel {
        /// Not sensitive; shown as-is.
        Normal = "normal",
        /// A password; masked in the UI.
        Password = "password",
        /// An API key; masked in the UI.
        ApiKey = "apiKey",
        /// A user name; masked in the UI.
        UserName = "userName",
    }
}
