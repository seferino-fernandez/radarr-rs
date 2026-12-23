//! The outcome of a finished command.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The result of a command that has finished executing.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum CommandResult {
        /// The result has not been determined.
        Unknown = "unknown",
        /// The command completed successfully.
        Successful = "successful",
        /// The command did not complete successfully.
        Unsuccessful = "unsuccessful",
    }
}
