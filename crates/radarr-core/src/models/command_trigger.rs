//! What caused a command to run.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The source that triggered a command's execution.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum CommandTrigger {
        /// The trigger is not known.
        Unspecified = "unspecified",
        /// Triggered manually by a user.
        Manual = "manual",
        /// Triggered automatically by a scheduled task.
        Scheduled = "scheduled",
    }
}
