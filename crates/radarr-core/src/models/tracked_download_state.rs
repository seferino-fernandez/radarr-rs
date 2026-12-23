//! The lifecycle stage of a tracked download.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The stage of a queue item's tracked download, from grab through import
    /// or failure.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum TrackedDownloadState {
        /// Actively downloading.
        Downloading = "downloading",
        /// The download finished but import is blocked (e.g. by a required
        /// action).
        ImportBlocked = "importBlocked",
        /// The download finished and is waiting to be imported.
        ImportPending = "importPending",
        /// Currently being imported into the library.
        Importing = "importing",
        /// Successfully imported into the library.
        Imported = "imported",
        /// The download failed and is waiting to be handled.
        FailedPending = "failedPending",
        /// The download failed.
        Failed = "failed",
        /// The download is being ignored.
        Ignored = "ignored",
    }
}
