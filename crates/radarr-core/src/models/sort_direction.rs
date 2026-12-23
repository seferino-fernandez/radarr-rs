//! The sort order applied to a list of records.

use super::wire_enum::wire_enum;

wire_enum! {
    request
    /// The direction records are sorted in.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum SortDirection {
        /// The server's default sort order.
        Default = "default",
        /// Ascending order.
        Ascending = "ascending" | "asc",
        /// Descending order.
        Descending = "descending" | "desc",
    }
}
