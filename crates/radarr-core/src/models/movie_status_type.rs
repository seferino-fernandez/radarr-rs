//! A movie's release/availability status.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Identifies a movie's status in its release lifecycle.
    ///
    /// Used both for
    /// [`MovieResource::status`](crate::models::MovieResource::status) and for
    /// the `minimum_availability` fields, such as
    /// [`MovieResource::minimum_availability`](crate::models::MovieResource::minimum_availability),
    /// that gate when Radarr will search for a movie.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum MovieStatusType {
        /// The release date is not yet announced.
        Tba = "tba",
        /// The movie has been announced.
        Announced = "announced",
        /// The movie is in cinemas.
        InCinemas = "inCinemas",
        /// The movie has been released (physical/digital).
        Released = "released",
        /// The movie has been deleted from the source (e.g. TMDB).
        Deleted = "deleted",
    }
}
