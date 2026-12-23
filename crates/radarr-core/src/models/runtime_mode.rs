//! How the Radarr process is being run.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The mode Radarr's process is running under.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum RuntimeMode {
        /// Running as an interactive console application.
        Console = "console",
        /// Running as a background service.
        Service = "service",
        /// Running as a system tray application.
        Tray = "tray",
    }
}
