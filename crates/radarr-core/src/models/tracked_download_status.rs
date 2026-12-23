//! The severity of a tracked download's issues.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The severity of any problem detected with a tracked download.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum TrackedDownloadStatus {
        /// No issues detected.
        Ok = "ok",
        /// A non-fatal issue was detected.
        Warning = "warning",
        /// A fatal issue was detected.
        Error = "error",
    }
}
