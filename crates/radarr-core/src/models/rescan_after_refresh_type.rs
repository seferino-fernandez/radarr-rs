//! When to rescan a movie's folder after refreshing its metadata.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Controls when Radarr rescans a movie's folder for file changes after a
    /// metadata refresh.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum RescanAfterRefreshType {
        /// Always rescan after a refresh.
        Always = "always",
        /// Only rescan after a manually triggered refresh.
        AfterManual = "afterManual",
        /// Never rescan automatically after a refresh.
        Never = "never",
    }
}
