//! The state of a single item in the download queue.

use super::wire_enum::wire_enum;

wire_enum! {
    request
    /// The current state of a queue item's download.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum QueueStatus {
        /// The status could not be determined.
        Unknown = "unknown",
        /// Waiting in the download client's queue.
        Queued = "queued",
        /// Paused in the download client.
        Paused = "paused",
        /// Actively downloading.
        Downloading = "downloading",
        /// The download has completed.
        Completed = "completed",
        /// The download failed.
        Failed = "failed",
        /// The download completed with a warning.
        Warning = "warning",
        /// Delayed pending the configured delay profile.
        Delay = "delay",
        /// The download client that owns this item is unavailable.
        DownloadClientUnavailable = "downloadClientUnavailable",
        /// Fell back to an alternate download client or protocol.
        Fallback = "fallback",
    }
}
