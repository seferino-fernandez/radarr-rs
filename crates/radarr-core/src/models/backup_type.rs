//! How a backup was triggered.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The event that produced a backup.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum BackupType {
        /// Taken automatically on the configured backup schedule.
        Scheduled = "scheduled",
        /// Triggered manually by a user.
        Manual = "manual",
        /// Taken automatically before an application update.
        Update = "update",
    }
}
