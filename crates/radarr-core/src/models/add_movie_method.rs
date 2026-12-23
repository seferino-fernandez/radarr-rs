//! How a movie was added to the library.

use super::wire_enum::wire_enum;

wire_enum! {
    request
    /// The mechanism that caused a movie to be added.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum AddMovieMethod {
        /// Added directly by the user.
        Manual = "manual",
        /// Added because it appeared on an import list.
        List = "list",
        /// Added as part of a movie collection.
        Collection = "collection",
    }
}
