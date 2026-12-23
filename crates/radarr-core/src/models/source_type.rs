//! Where a movie's alternative title came from.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The origin of an
    /// [`AlternativeTitleResource`](crate::models::AlternativeTitleResource).
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum SourceType {
        /// Sourced from TMDB.
        Tmdb = "tmdb",
        /// Sourced from Radarr's built-in title mappings.
        Mappings = "mappings",
        /// Entered manually by a user.
        User = "user",
        /// Sourced from an indexer's release title.
        Indexer = "indexer",
    }
}
