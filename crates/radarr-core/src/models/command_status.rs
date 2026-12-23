//! The lifecycle status of a command.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Where a command currently sits in its execution lifecycle.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum CommandStatus {
        /// Waiting to run.
        Queued = "queued",
        /// Currently running.
        Started = "started",
        /// Finished running.
        Completed = "completed",
        /// Finished with an error.
        Failed = "failed",
        /// Stopped before completion.
        Aborted = "aborted",
        /// Cancelled by a user.
        Cancelled = "cancelled",
        /// Left in an inconsistent state, e.g. by an application restart.
        Orphaned = "orphaned",
    }
}
