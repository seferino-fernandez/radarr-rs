//! The priority a queued command runs with.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The scheduling priority of a command in the queue.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum CommandPriority {
        /// Normal priority.
        Normal = "normal",
        /// Runs ahead of normal-priority commands.
        High = "high",
        /// Runs behind normal-priority commands.
        Low = "low",
    }
}
