//! The transport protocol a release is delivered over.

use super::wire_enum::wire_enum;

wire_enum! {
    request
    /// The download protocol a release or download client uses.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum DownloadProtocol {
        /// The protocol could not be determined.
        Unknown = "unknown",
        /// Usenet (NZB).
        Usenet = "usenet",
        /// The `BitTorrent` protocol.
        Torrent = "torrent",
    }
}
