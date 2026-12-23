//! How Radarr installs updates.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The mechanism used to deliver and install updates to this instance.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum UpdateMechanism {
        /// Radarr's own built-in updater.
        BuiltIn = "builtIn",
        /// A user-provided script handles updates.
        Script = "script",
        /// An external process manages updates (e.g. a container orchestrator).
        External = "external",
        /// Updates are managed through the system's APT package manager.
        Apt = "apt",
        /// Updates are managed by rebuilding/pulling a Docker image.
        Docker = "docker",
    }
}
