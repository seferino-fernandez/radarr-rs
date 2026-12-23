//! Kinds of filesystem entries on the Radarr host.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// A filesystem entry kind, preserving unknown server values.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum FileSystemEntityType {
        /// A parent entry.
        Parent = "parent",
        /// A drive entry.
        Drive = "drive",
        /// A folder entry.
        Folder = "folder",
        /// A file entry.
        File = "file",
    }
}
