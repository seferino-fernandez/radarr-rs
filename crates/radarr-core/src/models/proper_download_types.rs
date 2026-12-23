//! How Radarr handles proper and repack releases.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The policy applied to proper and repack releases.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ProperDownloadTypes {
        /// Prefer propers/repacks over the original release and upgrade to
        /// them automatically.
        PreferAndUpgrade = "preferAndUpgrade",
        /// Do not automatically upgrade to propers/repacks.
        DoNotUpgrade = "doNotUpgrade",
        /// Do not prefer propers/repacks over the original release.
        DoNotPrefer = "doNotPrefer",
    }
}
