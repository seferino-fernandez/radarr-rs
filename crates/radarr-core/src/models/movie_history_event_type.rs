//! The kinds of history events recorded for a movie.

use super::wire_enum::wire_enum;

wire_enum! {
    request
    /// The kind of event a [`HistoryResource`](crate::models::HistoryResource)
    /// represents.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum MovieHistoryEventType {
        /// The event type is not recognized.
        Unknown = "unknown",
        /// A release was grabbed from an indexer.
        Grabbed = "grabbed",
        /// A movie file was imported from a download folder.
        DownloadFolderImported = "downloadFolderImported",
        /// A download failed.
        DownloadFailed = "downloadFailed",
        /// A movie file was deleted.
        MovieFileDeleted = "movieFileDeleted",
        /// A movie file was imported from a movie folder.
        MovieFolderImported = "movieFolderImported",
        /// A movie file was renamed.
        MovieFileRenamed = "movieFileRenamed",
        /// A download was ignored.
        DownloadIgnored = "downloadIgnored",
    }
}

impl MovieHistoryEventType {
    /// Returns Radarr's integer history filter code, or `None` for an unrecognized value.
    ///
    /// ```
    /// use radarr_core::models::MovieHistoryEventType;
    /// assert_eq!(MovieHistoryEventType::MovieFileDeleted.code(), Some(6));
    /// ```
    pub fn code(&self) -> Option<i32> {
        match self {
            Self::Unknown => Some(0),
            Self::Grabbed => Some(1),
            Self::DownloadFolderImported => Some(3),
            Self::DownloadFailed => Some(4),
            Self::MovieFileDeleted => Some(6),
            Self::MovieFolderImported => Some(7),
            Self::MovieFileRenamed => Some(8),
            Self::DownloadIgnored => Some(9),
            Self::Other(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MovieHistoryEventType::*;

    #[test]
    fn history_event_codes_are_pinned() {
        assert_eq!(Unknown.code(), Some(0));
        assert_eq!(Grabbed.code(), Some(1));
        assert_eq!(DownloadFolderImported.code(), Some(3));
        assert_eq!(DownloadFailed.code(), Some(4));
        assert_eq!(MovieFileDeleted.code(), Some(6));
        assert_eq!(MovieFolderImported.code(), Some(7));
        assert_eq!(MovieFileRenamed.code(), Some(8));
        assert_eq!(DownloadIgnored.code(), Some(9));
        assert_eq!(Other("future".into()).code(), None);
    }
}
