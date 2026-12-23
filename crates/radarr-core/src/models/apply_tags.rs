//! How tags should be applied during a bulk edit.

use super::wire_enum::wire_enum;

wire_enum! {
    request
    /// The strategy for combining a new set of tags with a resource's existing
    /// tags.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ApplyTags {
        /// Add the given tags to the existing set.
        Add = "add",
        /// Remove the given tags from the existing set.
        Remove = "remove",
        /// Replace the existing set of tags with the given tags.
        Replace = "replace",
    }
}
