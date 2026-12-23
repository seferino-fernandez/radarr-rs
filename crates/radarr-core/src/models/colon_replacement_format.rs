//! How colons are handled when building file and folder names.

use super::wire_enum::wire_enum;

wire_enum! {
    request
    /// The replacement applied to colons in generated file names.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ColonReplacementFormat {
        /// Remove the colon entirely.
        Delete = "delete",
        /// Replace the colon with a dash.
        Dash = "dash",
        /// Replace the colon with a space and a dash.
        SpaceDash = "spaceDash",
        /// Replace the colon with a space, a dash, and a space.
        SpaceDashSpace = "spaceDashSpace",
        /// Replace the colon using context-aware rules.
        Smart = "smart",
    }
}
